//! El servidor contra los datos reales de data/build, por HTTP en memoria.
use axum::{Router, body::Body, http::Request, http::StatusCode, http::header};
use ctrl_h::*;
use http_body_util::BodyExt;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use tower::ServiceExt;

fn build() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data/build")
}

static DATOS: LazyLock<Arc<Datos>> =
    LazyLock::new(|| Arc::new(Datos::cargar(&build()).expect("corre antes el etl")));

/// Los registros sin pasar por las consultas, para calcular aparte lo esperado.
static CRUDOS: LazyLock<Vec<Registro>> = LazyLock::new(|| {
    leer_bin(&mut std::fs::File::open(build().join("llamadas.bin")).unwrap()).unwrap()
});

struct Respuesta {
    estado: StatusCode,
    cabeceras: axum::http::HeaderMap,
    cuerpo: Vec<u8>,
}

impl Respuesta {
    fn cabecera(&self, nombre: header::HeaderName) -> &str {
        self.cabeceras
            .get(nombre)
            .map_or("", |v| v.to_str().unwrap())
    }

    fn json(&self) -> Value {
        serde_json::from_slice(&self.cuerpo).unwrap()
    }
}

async fn pedir(app: Router, uri: &str, extra: &[(header::HeaderName, &str)]) -> Respuesta {
    let mut pedido = Request::get(uri);
    for (k, v) in extra {
        pedido = pedido.header(k, *v);
    }
    let r = app
        .oneshot(pedido.body(Body::empty()).unwrap())
        .await
        .unwrap();
    Respuesta {
        estado: r.status(),
        cabeceras: r.headers().clone(),
        cuerpo: r.into_body().collect().await.unwrap().to_bytes().to_vec(),
    }
}

async fn api(uri: &str) -> Respuesta {
    let app = rutas(DATOS.clone(), Path::new("no-hay-web"), &build());
    pedir(app, uri, &[]).await
}

async fn ok(uri: &str) -> Value {
    let r = api(uri).await;
    assert_eq!(r.estado, StatusCode::OK, "{uri}");
    r.json()
}

fn n(v: &Value) -> u64 {
    v.as_u64().unwrap()
}

fn suma(v: &Value) -> u64 {
    v.as_array().unwrap().iter().map(n).sum()
}

fn cat(nombre: &str) -> u8 {
    CATEGORIAS.iter().position(|c| *c == nombre).unwrap() as u8
}

fn es_sensible(r: &Registro) -> bool {
    SENSIBLES.contains(&CATEGORIAS[r.categoria as usize])
}

fn dia(f: &str) -> u16 {
    DATOS.dia(f).unwrap()
}

/// Id de la colonia con más llamadas.
fn colonia_grande() -> usize {
    let t = totales_por(&CRUDOS, DATOS.catalogo().colonias.len(), |r| {
        r.colonia as usize
    });
    (0..t.len()).max_by_key(|&i| t[i]).unwrap()
}

#[tokio::test]
async fn meta() {
    let m = ok("/api/meta").await;
    assert_eq!(n(&m["total"]), 2_297_074);
    assert_eq!(m["desde"], "2018-01-01");
    assert_eq!(m["hasta"], "2025-09-30");
    assert_eq!(m["comparable_hasta"], "2025-08-31");
    assert_eq!(m["categorias"].as_array().unwrap().len(), 9);
    assert_eq!(m["tipos_tormenta"].as_array().unwrap().len(), 4);
    assert_eq!(m["sensibles"], serde_json::json!(["medica", "violencia"]));
    assert_eq!(m["fuentes"].as_array().unwrap().len(), 11);
}

/// Cada indicador dice de qué año, de qué nivel y de dónde salió; ninguno es de una colonia.
#[tokio::test]
async fn contexto_con_fuente_anio_y_nivel() {
    let lista = ok("/api/contexto").await;
    let lista = lista.as_array().unwrap();
    assert_eq!(lista.len(), 4);
    for x in lista {
        assert!(x["valor"].is_number(), "{x}");
        assert!((2020..=2026).contains(&n(&x["anio"])), "{x}");
        let nivel = x["nivel"].as_str().unwrap();
        assert!(["municipio", "zona metropolitana", "estado"].contains(&nivel));
        assert!(x["url"].as_str().unwrap().starts_with("https://"), "{x}");
        for campo in ["id", "nombre", "unidad", "lugar", "nota", "fuente"] {
            assert!(!x[campo].as_str().unwrap().is_empty(), "{campo}: {x}");
        }
    }
}

#[tokio::test]
async fn tormenta_de_control() {
    let t = ok("/api/tormenta/2022-07-16").await;
    assert_eq!(n(&t["total"]), 136);
    assert_eq!(suma(&t["horas"]), 136);
    assert_eq!(suma(&t["tipos"]), 136);
    let colonias = t["colonias"].as_array().unwrap();
    assert_eq!(colonias.iter().map(|c| n(&c["total"])).sum::<u64>(), 136);
    for c in colonias {
        assert_eq!(suma(&c["horas"]), n(&c["total"]));
        assert_eq!(suma(&c["tipos"]), n(&c["total"]));
    }
    let orden: Vec<_> = colonias
        .iter()
        .map(|c| (std::cmp::Reverse(n(&c["total"])), n(&c["id"])))
        .collect();
    assert!(orden.is_sorted());

    // normal y veces de la ciudad, calculados aparte
    let de_2022 = CRUDOS
        .iter()
        .filter(|r| r.categoria == 0 && fecha(r.dia).0 == 2022)
        .count();
    let normal = (de_2022 - 136) as f64 / 364.0;
    assert_eq!(t["normal"], (normal * 100.0).round() / 100.0);
    assert_eq!(t["veces"], (136.0 / normal * 10.0).round() / 10.0);
}

#[tokio::test]
async fn lluvia_de_una_tormenta() {
    let l = ok("/api/tormenta/2022-07-16").await["lluvia"].clone();
    let con_lluvia: Vec<usize> = (0..24).filter(|&h| l["aeropuerto"][h] == true).collect();
    assert_eq!(con_lluvia, [0, 1, 2, 3]);
    assert_eq!(l["mm"].as_array().unwrap().len(), 24);
    // Open-Meteo marca 12.2 mm a las 16:00: es lo caído en la hora 15
    assert_eq!(l["mm"][15], 12.2);
    assert_eq!(l["pico"], 2);
    assert_eq!(l["inicio"], "2022-07-16T00:00");
    assert_eq!(l["horas_despues"], 2);
}

#[tokio::test]
async fn episodio_que_cruza_medianoche() {
    let l = ok("/api/tormenta/2024-08-18").await["lluvia"].clone();
    assert_eq!(l["pico"], 1);
    assert_eq!(l["inicio"], "2024-08-17T20:00");
    assert_eq!(l["horas_despues"], 5);
}

/// Recalcula aparte: recorre las horas llevando la cuenta de las secas seguidas.
#[tokio::test]
async fn llamadas_al_empezar_a_llover() {
    let r = ok("/api/lluvia").await;
    let lluvia: Value =
        serde_json::from_slice(&std::fs::read(build().join("lluvia.json")).unwrap()).unwrap();
    let aeropuerto = lluvia["aeropuerto"].as_array().unwrap();
    let horas = (usize::from(dia("2025-08-31")) + 1) * 24;

    let mut llamadas = vec![0.0; horas];
    for x in CRUDOS.iter().filter(|x| x.categoria == 0) {
        let i = usize::from(x.dia) * 24 + usize::from(x.hora);
        if i < horas {
            llamadas[i] += 1.0;
        }
    }
    let clave = |i: usize| (fecha((i / 24) as u16).1, i % 24);
    let mut usual = std::collections::HashMap::new();
    for (i, n) in llamadas.iter().enumerate() {
        let e = usual.entry(clave(i)).or_insert((0.0, 0.0));
        (e.0, e.1) = (e.0 + n, e.1 + 1.0);
    }
    let (mut inicios, mut secas) = (Vec::new(), 0);
    for (i, x) in aeropuerto.iter().take(horas).enumerate() {
        if *x == true && secas >= 12 && i + 8 < horas {
            inicios.push(i);
        }
        // "Sin reporte" (null) corta la cuenta igual que la lluvia
        secas = if *x == false { secas + 1 } else { 0 };
    }

    assert_eq!(r["episodios"], inicios.len());
    assert_eq!(r["seco_antes"], 12);
    assert_eq!(r["desde"], "2018-01-01");
    assert_eq!(r["hasta"], "2025-08-31");
    assert_eq!(
        r["horas"],
        serde_json::json!((-3..=8).collect::<Vec<i32>>())
    );
    let cuantos = inicios.len() as f64;
    let cerca = |v: &Value, x: f64, paso: f64| (v.as_f64().unwrap() - x).abs() <= paso / 2.0 + 1e-9;
    for (j, k) in (-3isize..=8).enumerate() {
        let horas_k = inicios.iter().map(|i| i.wrapping_add_signed(k));
        let n: f64 = horas_k.clone().map(|i| llamadas[i]).sum();
        let u: f64 = horas_k
            .map(|i| usual[&clave(i)].0 / usual[&clave(i)].1)
            .sum();
        assert!(cerca(&r["llamadas"][j], n / cuantos, 0.01), "llamadas {k}");
        assert!(cerca(&r["usual"][j], u / cuantos, 0.01), "usual {k}");
        assert!(cerca(&r["veces"][j], n / u, 0.1), "veces {k}");
    }
}

#[tokio::test]
async fn dias_con_mas_tormenta() {
    let lista = ok("/api/tormentas").await;
    let lista = lista.as_array().unwrap();
    assert_eq!(lista.len(), 50);
    let orden: Vec<_> = lista
        .iter()
        .map(|d| (std::cmp::Reverse(n(&d["total"])), d["fecha"].as_str()))
        .collect();
    assert!(orden.is_sorted());
    for d in &lista[..5] {
        let t = ok(&format!("/api/tormenta/{}", d["fecha"].as_str().unwrap())).await;
        assert_eq!(t["total"], d["total"]);
    }
}

#[tokio::test]
async fn consultas_invalidas() {
    let colonias = DATOS.catalogo().colonias.len();
    let fuera = format!("/api/serie?grano=mes&colonia={colonias}");
    let malas = [
        "/api/tormenta/16-07-2022",
        "/api/tormenta/2022-7-16",
        "/api/tormenta/+022-07-16",
        "/api/tormenta/2023-02-30",
        "/api/tormenta/2022-13-01",
        "/api/tormenta/2017-12-31",
        "/api/tormenta/2025-10-01",
        "/api/mapa?desde=2022-01-01",
        "/api/mapa?hasta=2022-01-31",
        "/api/mapa?desde=ayer&hasta=2022-01-31",
        "/api/mapa?desde=2023-02-30&hasta=2023-03-31",
        "/api/mapa?desde=2022-02-01&hasta=2022-01-31",
        "/api/mapa?desde=2022-01-01&hasta=2030-01-01",
        "/api/mapa?desde=2022-01-01&hasta=2022-01-31&cat=nada",
        "/api/mapa?desde=2022-01-01&hasta=2022-01-31&cat=",
        "/api/serie",
        "/api/serie?grano=anio",
        "/api/serie?grano=mes&colonia=centro",
        "/api/serie?grano=mes&colonia=-1",
        "/api/serie?grano=mes&cat=nada",
        "/api/serie?grano=dia&desde=2022-02-02&hasta=2022-02-01",
        &fuera,
    ];
    for uri in malas {
        let r = api(uri).await;
        assert_eq!(r.estado, StatusCode::BAD_REQUEST, "{uri}");
        assert!(r.json()["error"].is_string(), "{uri}");
        assert_eq!(r.cabecera(header::CACHE_CONTROL), "no-store");
    }
    for uri in ["/api", "/api/", "/api/nada", "/api/tormenta/2022-07-16/x"] {
        let r = api(uri).await;
        assert_eq!(r.estado, StatusCode::NOT_FOUND, "{uri}");
        assert!(r.json()["error"].is_string(), "{uri}");
    }
}

#[tokio::test]
async fn serie_de_la_ciudad() {
    for (grano, largo, inicio) in [("dia", 2830, "2018-01-01"), ("mes", 93, "2018-01-01")] {
        let s = ok(&format!("/api/serie?grano={grano}")).await;
        let valores = s["valores"].as_array().unwrap();
        assert_eq!(valores.len(), largo);
        assert_eq!(valores.iter().map(n).sum::<u64>(), 2_297_074);
        assert_eq!(s["inicio"], inicio);
        assert_eq!(s["excluye"], serde_json::json!([]));
    }
}

#[tokio::test]
async fn mapa_sin_categoria_excluye_sensibles() {
    let m = ok("/api/mapa?desde=2018-01-01&hasta=2025-09-30").await;
    let esperado = CRUDOS.iter().filter(|r| !es_sensible(r)).count() as u64;
    assert_eq!(n(&m["total"]), esperado);
    assert_eq!(m["excluye"], serde_json::json!(SENSIBLES));
    let colonias = m["colonias"].as_array().unwrap();
    assert_eq!(colonias.iter().map(|c| n(&c["n"])).sum::<u64>(), esperado);
    assert!(colonias.iter().all(|c| n(&c["meses_ocultos"]) == 0));
    let catalogo = &DATOS.catalogo().colonias;
    let sin: u64 = colonias
        .iter()
        .filter(|c| catalogo[n(&c["id"]) as usize].cvegeo.is_none())
        .map(|c| n(&c["n"]))
        .sum();
    assert_eq!(n(&m["sin_poligono"]), sin);
}

#[tokio::test]
async fn privacidad_por_colonia() {
    let id = colonia_grande();
    for s in SENSIBLES {
        for uri in [
            format!("/api/serie?grano=dia&colonia={id}&cat={s}"),
            format!("/api/serie?grano=mes&colonia={id}&cat={s}&desde=2022-01-02&hasta=2022-01-31"),
            format!("/api/serie?grano=mes&colonia={id}&cat={s}&desde=2022-01-01&hasta=2022-01-30"),
            format!("/api/mapa?cat={s}&desde=2022-01-02&hasta=2022-01-31"),
            format!("/api/mapa?cat={s}&desde=2022-01-01&hasta=2022-01-30"),
            format!("/api/mapa?cat={s}&desde=2024-02-01&hasta=2024-02-28"),
        ] {
            assert_eq!(api(&uri).await.estado, StatusCode::BAD_REQUEST, "{uri}");
        }
    }
    // Sin categoría, la serie de una colonia tampoco incluye las sensibles
    let s = ok(&format!("/api/serie?grano=dia&colonia={id}")).await;
    assert_eq!(s["excluye"], serde_json::json!(SENSIBLES));
    let esperado = CRUDOS
        .iter()
        .filter(|r| r.colonia as usize == id && !es_sensible(r))
        .count() as u64;
    assert_eq!(suma(&s["valores"]), esperado);
    // La ciudad completa sí se publica por día
    let s = ok("/api/serie?grano=dia&cat=violencia").await;
    assert_eq!(s["excluye"], serde_json::json!([]));
}

#[test]
fn ninguna_celda_sensible_de_1_a_4() {
    let (desde, hasta) = DATOS.limites();
    for s in SENSIBLES {
        let mut ocultas = 0;
        for id in 0..DATOS.catalogo().colonias.len() {
            let serie = DATOS
                .serie(Some(id), Some(cat(s)), desde, hasta, Grano::Mes)
                .unwrap();
            for v in &serie.valores {
                match v {
                    Some(v) => assert!(!(1..=4).contains(v), "colonia {id}, {s}: {v}"),
                    None => ocultas += 1,
                }
            }
        }
        assert!(ocultas > 0);
    }
}

#[test]
fn restar_rangos_no_revela_nada() {
    for s in SENSIBLES {
        let c = Some(cat(s));
        let por_id = |desde, hasta| {
            let mut v = vec![(0, 0); DATOS.catalogo().colonias.len()];
            for x in DATOS.mapa(dia(desde), dia(hasta), c).unwrap().colonias {
                v[x.id] = (x.n, x.meses_ocultos);
            }
            v
        };
        let ambos = por_id("2022-01-01", "2022-02-28");
        let enero = por_id("2022-01-01", "2022-01-31");
        let febrero = por_id("2022-02-01", "2022-02-28");
        for (id, a) in ambos.iter().enumerate() {
            assert_eq!(a.0, enero[id].0 + febrero[id].0, "colonia {id}");
            assert_eq!(a.1, enero[id].1 + febrero[id].1, "colonia {id}");
            assert!(enero[id].0 == 0 || enero[id].0 >= 5);
        }
        let m = DATOS.mapa(dia("2022-01-01"), dia("2022-01-31"), c).unwrap();
        assert_eq!(m.total, m.colonias.iter().map(|x| x.n).sum::<u32>());
    }
}

/// Total de la ciudad menos lo publicado por colonia = suma de las celdas ocultas. Con pocas celdas
/// ocultas en un mes, esa resta las delataría; se comprueba que con estos datos nunca pasa.
#[test]
fn restar_de_la_ciudad_no_aisla_una_celda() {
    for s in SENSIBLES {
        let c = cat(s);
        let mut celdas = std::collections::HashMap::new();
        for r in CRUDOS.iter().filter(|r| r.categoria == c) {
            let (a, m, _) = fecha(r.dia);
            *celdas.entry((a, m, r.colonia)).or_insert(0u32) += 1;
        }
        let mut meses = std::collections::HashMap::new();
        for ((a, m, _), x) in celdas {
            if x < 5 {
                let e = meses.entry((a, m)).or_insert((0u32, 0u32));
                (e.0, e.1) = (e.0 + 1, e.1 + x);
            }
        }
        for (mes, (cuantas, total)) in meses {
            assert!(cuantas >= 10, "{s} {mes:?}: {cuantas} celdas ocultas");
            assert!(total > cuantas && total < 4 * cuantas, "{s} {mes:?}");
        }
    }
}

#[tokio::test]
async fn archivos_privados_y_estaticos() {
    let base = std::env::temp_dir().join(format!("ctrl_h_web_{}", std::process::id()));
    let (web, datos) = (base.join("web"), base.join("build"));
    std::fs::create_dir_all(web.join("assets")).unwrap();
    std::fs::create_dir_all(&datos).unwrap();
    let largo = "x".repeat(2000);
    std::fs::write(web.join("index.html"), "<!doctype html><p>inicio</p>").unwrap();
    std::fs::write(web.join("assets/app.js"), &largo).unwrap();
    for nombre in [
        "mapa.pmtiles",
        "colonias.geojson",
        "llamadas.bin",
        "catalogo.json",
    ] {
        std::fs::write(datos.join(nombre), &largo).unwrap();
    }
    let app = rutas(DATOS.clone(), &web, &datos);
    let gzip = (header::ACCEPT_ENCODING, "gzip, br");

    for uri in [
        "/datos/llamadas.bin",
        "/datos/catalogo.json",
        "/datos/lluvia.json",
        "/datos/%6Clamadas.bin",
        "/datos/x/../llamadas.bin",
        "/datos",
        "/datos/",
    ] {
        let r = pedir(app.clone(), uri, &[]).await;
        assert_eq!(r.estado, StatusCode::NOT_FOUND, "{uri}");
    }
    for uri in [
        "/llamadas.bin",
        "/..%2fbuild%2fllamadas.bin",
        "/..%5cbuild%5cllamadas.bin",
        "/assets/..%2f..%2fbuild%2fcatalogo.json",
    ] {
        let r = pedir(app.clone(), uri, &[]).await;
        assert!(!r.cuerpo.starts_with(b"xxxx"), "{uri}");
    }

    let rango = (header::RANGE, "bytes=10-109");
    let r = pedir(app.clone(), "/datos/mapa.pmtiles", &[rango, gzip.clone()]).await;
    assert_eq!(r.estado, StatusCode::PARTIAL_CONTENT);
    assert_eq!(r.cuerpo.len(), 100);
    assert_eq!(r.cabecera(header::CONTENT_ENCODING), "");
    assert_eq!(r.cabecera(header::CACHE_CONTROL), "public, max-age=3600");

    for uri in ["/datos/colonias.geojson", "/assets/app.js", "/api/meta"] {
        let r = pedir(app.clone(), uri, std::slice::from_ref(&gzip)).await;
        assert_eq!(r.estado, StatusCode::OK, "{uri}");
        assert!(!r.cabecera(header::CONTENT_ENCODING).is_empty(), "{uri}");
    }
    let r = pedir(app.clone(), "/assets/app.js", &[]).await;
    assert!(r.cabecera(header::CACHE_CONTROL).contains("immutable"));

    for uri in ["/", "/colonia/12", "/assets/no-existe.js"] {
        let r = pedir(app.clone(), uri, &[]).await;
        assert_eq!(r.estado, StatusCode::OK, "{uri}");
        assert!(r.cuerpo.starts_with(b"<!doctype"), "{uri}");
        assert_eq!(r.cabecera(header::CACHE_CONTROL), "no-cache", "{uri}");
    }
    let r = pedir(app.clone(), "/datos/relieve.pmtiles", &[]).await;
    assert_eq!(r.estado, StatusCode::NOT_FOUND);
    assert_eq!(r.cabecera(header::CACHE_CONTROL), "no-store");
    std::fs::remove_dir_all(base).unwrap();
}
