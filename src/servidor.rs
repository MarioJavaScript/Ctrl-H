//! Rutas HTTP: leen parámetros y llaman a `consultas`; sirven la web y los archivos del mapa.
use crate::{CATEGORIAS, COMPARABLE_HASTA, Datos, Grano, SENSIBLES, TORMENTA};
use axum::{
    Json, Router,
    extract::{Path as Ruta, Query, Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use serde_json::{Value, json};
use std::{collections::HashMap, path::Path, sync::Arc};
use tower_http::{
    compression::{CompressionLayer, Predicate, predicate::SizeAbove},
    services::{ServeDir, ServeFile},
};

/// Los únicos archivos de data/build que se publican. llamadas.bin y catalogo.json NUNCA.
const PUBLICOS: [&str; 7] = [
    "colonias.geojson",
    "mapa.pmtiles",
    "edificios.pmtiles",
    "relieve.pmtiles",
    "arroyos.geojson",
    "calor.png",
    "calor.json",
];

/// Indicadores del municipio, la zona metropolitana o el estado: no existen por colonia.
const CONTEXTO: &str = include_str!("../data/ref/contexto.json");

/// (dato, fuente, licencia, url)
const FUENTES: [[&str; 4]; 11] = [
    [
        "Llamadas al 911",
        "Hugging Face, Marcelinux/llamadas911_colonias_hermosillo_2018_2025",
        "CC BY 4.0",
        "https://huggingface.co/datasets/Marcelinux/llamadas911_colonias_hermosillo_2018_2025",
    ],
    [
        "Límites de colonias",
        "INEGI, DCAH 2025",
        "Términos de libre uso del INEGI",
        "https://www.inegi.org.mx/programas/dcah/",
    ],
    [
        "Lluvia estimada por hora",
        "Open-Meteo",
        "CC BY 4.0; la consulta gratuita es para uso no comercial",
        "https://open-meteo.com/",
    ],
    [
        "Reportes del aeropuerto",
        "METAR de MMHO, Iowa Environmental Mesonet",
        "Dominio público",
        "https://mesonet.agron.iastate.edu/",
    ],
    [
        "Edificios",
        "Microsoft Global ML Building Footprints",
        "ODbL",
        "https://github.com/microsoft/GlobalMLBuildingFootprints",
    ],
    [
        "Alturas",
        "Google Open Buildings 2.5D Temporal",
        "CC BY 4.0",
        "https://sites.research.google/gr/open-buildings/temporal/",
    ],
    [
        "Calles",
        "OpenStreetMap vía Protomaps",
        "ODbL",
        "https://www.openstreetmap.org/copyright",
    ],
    [
        "Relieve",
        "Terrain Tiles de Mapzen; en México, INEGI, Relieve continental, 2016",
        "Libre con crédito",
        "https://registry.opendata.aws/terrain-tiles/",
    ],
    [
        "Arroyos",
        "INEGI Red Hidrográfica 1:50 000 edición 2.0",
        "Términos de libre uso del INEGI",
        "https://www.inegi.org.mx/temas/hidrografia/",
    ],
    [
        "Temperatura de la superficie",
        "NASA GIBS, MODIS Terra MOD11A2",
        "Datos abiertos de NASA",
        "https://nasa-gibs.github.io/gibs-api-docs/",
    ],
    [
        "Foto aérea",
        "Esri, Vantor, Earthstar Geographics y la comunidad de usuarios SIG",
        "Términos de Esri",
        "https://www.arcgis.com/home/item.html?id=10df2279f9684e4a9f6a7f08febac2a9",
    ],
];

const TIPOS_COMPRIMIBLES: [&str; 5] = [
    "application/json",
    "application/geo+json",
    "application/javascript",
    "text/javascript",
    "text/css",
];

type Estado = State<Arc<Datos>>;
type Parametros = Query<HashMap<String, String>>;

struct Fallo(StatusCode, String);

impl From<String> for Fallo {
    fn from(mensaje: String) -> Self {
        Fallo(StatusCode::BAD_REQUEST, mensaje)
    }
}

impl IntoResponse for Fallo {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

fn falta<'a>(p: &'a HashMap<String, String>, nombre: &str) -> Result<&'a str, String> {
    p.get(nombre)
        .map(String::as_str)
        .ok_or_else(|| format!("falta el parámetro '{nombre}'"))
}

fn categoria(p: &HashMap<String, String>) -> Result<Option<u8>, String> {
    p.get("cat")
        .map(|c| {
            let i = CATEGORIAS.iter().position(|x| x == c);
            i.map(|i| i as u8)
                .ok_or_else(|| format!("categoría desconocida '{c}'"))
        })
        .transpose()
}

async fn meta(State(d): Estado) -> Json<Value> {
    let (desde, hasta) = d.limites();
    let colonias = &d.catalogo().colonias;
    let fuentes: Vec<Value> = FUENTES
        .iter()
        .map(|[dato, fuente, licencia, url]| {
            json!({ "dato": dato, "fuente": fuente, "licencia": licencia, "url": url })
        })
        .collect();
    Json(json!({
        "colonias": colonias,
        "categorias": CATEGORIAS,
        "sensibles": SENSIBLES,
        "tipos_tormenta": TORMENTA,
        "desde": d.texto_fecha(desde),
        "hasta": d.texto_fecha(hasta),
        "total": d.total(),
        "comparable_hasta": format!("{}-{:02}-{:02}", COMPARABLE_HASTA.0, COMPARABLE_HASTA.1, COMPARABLE_HASTA.2),
        "aviso": "Son llamadas al 911, no hechos confirmados",
        "fuentes": fuentes,
    }))
}

async fn mapa(State(d): Estado, Query(p): Parametros) -> Result<Response, Fallo> {
    let desde = d.dia(falta(&p, "desde")?)?;
    let hasta = d.dia(falta(&p, "hasta")?)?;
    Ok(Json(d.mapa(desde, hasta, categoria(&p)?)?).into_response())
}

async fn serie(State(d): Estado, Query(p): Parametros) -> Result<Response, Fallo> {
    let grano = match falta(&p, "grano")? {
        "dia" => Grano::Dia,
        "mes" => Grano::Mes,
        g => return Err(format!("grano desconocido '{g}': usa dia o mes").into()),
    };
    let colonia = p
        .get("colonia")
        .map(|c| {
            c.parse::<usize>()
                .map_err(|_| format!("colonia '{c}' no es un número"))
        })
        .transpose()?;
    let (primero, ultimo) = d.limites();
    let desde = p.get("desde").map_or(Ok(primero), |f| d.dia(f))?;
    let hasta = p.get("hasta").map_or(Ok(ultimo), |f| d.dia(f))?;
    let serie = d.serie(colonia, categoria(&p)?, desde, hasta, grano)?;
    Ok(Json(serie).into_response())
}

async fn tormentas(State(d): Estado) -> Response {
    Json(d.tormentas(50)).into_response()
}

async fn tormenta(State(d): Estado, Ruta(fecha): Ruta<String>) -> Result<Response, Fallo> {
    Ok(Json(d.tormenta(d.dia(&fecha)?)?).into_response())
}

async fn contexto() -> Response {
    ([(header::CONTENT_TYPE, "application/json")], CONTEXTO).into_response()
}

async fn lluvia(State(d): Estado) -> Response {
    Json(d.respuesta_lluvia()).into_response()
}

async fn api_desconocida() -> Fallo {
    Fallo(StatusCode::NOT_FOUND, "ruta desconocida".into())
}

async fn no_encontrado() -> StatusCode {
    StatusCode::NOT_FOUND
}

/// Cache-Control según la ruta y la respuesta.
async fn cache(pedido: Request, siguiente: Next) -> Response {
    let ruta = pedido.uri().path().to_owned();
    let mut r = siguiente.run(pedido).await;
    let estado = r.status();
    let html = r
        .headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|t| t.as_bytes().starts_with(b"text/html"));
    let valor = if estado.is_client_error() || estado.is_server_error() {
        "no-store"
    } else if html {
        "no-cache"
    } else if ruta.starts_with("/api/") || ruta.starts_with("/datos/") {
        "public, max-age=3600"
    } else if ruta.starts_with("/assets/") {
        "public, max-age=31536000, immutable"
    } else {
        return r;
    };
    r.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static(valor));
    r
}

pub fn rutas(datos: Arc<Datos>, web: &Path, build: &Path) -> Router {
    let mut router = Router::new()
        .route("/api/meta", get(meta))
        .route("/api/lluvia", get(lluvia))
        .route("/api/contexto", get(contexto))
        .route("/api/mapa", get(mapa))
        .route("/api/serie", get(serie))
        .route("/api/tormentas", get(tormentas))
        .route("/api/tormenta/{fecha}", get(tormenta));
    for base in ["/api", "/api/", "/api/{*resto}"] {
        router = router.route(base, get(api_desconocida));
    }
    for base in ["/datos", "/datos/", "/datos/{*resto}"] {
        router = router.route(base, get(no_encontrado));
    }
    for nombre in PUBLICOS {
        let archivo = ServeFile::new(build.join(nombre));
        router = router.route_service(&format!("/datos/{nombre}"), archivo);
    }
    // Los .pmtiles se piden por partes (Range): solo se comprime texto
    let comprimir = SizeAbove::new(32).and(
        |_: StatusCode,
         _: axum::http::Version,
         h: &axum::http::HeaderMap,
         _: &axum::http::Extensions| {
            h.get(header::CONTENT_TYPE)
                .and_then(|t| t.to_str().ok())
                .is_some_and(|t| TIPOS_COMPRIMIBLES.iter().any(|c| t.starts_with(c)))
        },
    );
    router
        .fallback_service(ServeDir::new(web).fallback(ServeFile::new(web.join("index.html"))))
        .layer(CompressionLayer::new().compress_when(comprimir))
        .layer(middleware::from_fn(cache))
        .with_state(datos)
}
