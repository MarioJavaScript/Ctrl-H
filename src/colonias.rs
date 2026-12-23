//! Unión de los nombres de colonia del 911 con los polígonos de INEGI (data/build/colonias.geojson).
use crate::{Registro, Res, normalizar};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

/// Nombre que usa el 911 cuando no hay colonia: no es una colonia y no va en la tabla.
pub const SIN_COLONIA: &str = "SIN COLONIA";

/// Palabras que se ignoran al comparar nombres por llave.
const SOBRAN: [&str; 17] = [
    "FRACCIONAMIENTO",
    "FRACC",
    "RESIDENCIAL",
    "RESID",
    "RDCIAL",
    "COLONIA",
    "COL",
    "SECCION",
    "SECC",
    "ETAPA",
    "EL",
    "LA",
    "LOS",
    "LAS",
    "DE",
    "DEL",
    "Y",
];

/// Un asentamiento de INEGI (propiedades de cada polígono del GeoJSON).
#[derive(Clone, Debug, Deserialize)]
pub struct Asentamiento {
    pub cvegeo: String,
    pub nombre: String,
    pub tipo: String,
}

/// Colonia del catálogo: `cvegeo` es None si no tiene polígono.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Colonia {
    pub nombre: String,
    pub cvegeo: Option<String>,
}

/// Una fila de data/ref/colonias.csv.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FilaColonia {
    pub nombre_911: String,
    pub total: u32,
    pub cvegeo: String,
    pub nombre_inegi: String,
    pub confianza: String,
    pub revisado: String,
}

impl FilaColonia {
    /// Exacta o revisada por una persona ("si" con cvegeo vacío = revisada: no tiene polígono).
    pub fn resuelta(&self) -> bool {
        self.confianza == "exacta" || self.revisado == "si"
    }

    pub fn une(&self) -> bool {
        !self.cvegeo.is_empty() && self.resuelta()
    }
}

/// Asentamientos en el orden del archivo (de mayor a menor área).
pub fn leer_asentamientos(ruta: &Path) -> Res<Vec<Asentamiento>> {
    #[derive(Deserialize)]
    struct Coleccion {
        features: Vec<Rasgo>,
    }
    #[derive(Deserialize)]
    struct Rasgo {
        properties: Asentamiento,
    }
    let texto = std::fs::read_to_string(ruta).map_err(|e| {
        format!(
            "{}: {e}. Se genera con el comando de mapshaper documentado al inicio de src/bin/etl.rs",
            ruta.display()
        )
    })?;
    let c: Coleccion =
        serde_json::from_str(&texto).map_err(|e| format!("{}: {e}", ruta.display()))?;
    Ok(c.features.into_iter().map(|f| f.properties).collect())
}

/// Texto sin las palabras de SOBRAN ni separadores. Vacía = no coincide con nada.
pub fn llave(s: &str) -> String {
    let n = normalizar(s);
    n.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|p| !p.is_empty() && !SOBRAN.contains(p))
        .collect()
}

/// Índices para proponer: nombre normalizado -> (primero, cuántos), y llave -> primero.
struct Indices {
    exacto: HashMap<String, (usize, usize)>,
    por_llave: HashMap<String, usize>,
}

impl Indices {
    fn nuevo(asentamientos: &[Asentamiento]) -> Self {
        let mut ix = Indices {
            exacto: HashMap::new(),
            por_llave: HashMap::new(),
        };
        for (i, a) in asentamientos.iter().enumerate() {
            ix.exacto.entry(normalizar(&a.nombre)).or_insert((i, 0)).1 += 1;
            for l in [llave(&a.nombre), llave(&format!("{} {}", a.tipo, a.nombre))] {
                if !l.is_empty() {
                    ix.por_llave.entry(l).or_insert(i);
                }
            }
        }
        ix
    }

    /// (asentamiento propuesto, confianza). Nunca une por parecido.
    fn proponer(&self, nombre: &str) -> (Option<usize>, &'static str) {
        match self.exacto.get(&normalizar(nombre)) {
            Some(&(i, 1)) => return (Some(i), "exacta"),
            Some(&(i, _)) => return (Some(i), "revisar"),
            None => {}
        }
        (self.por_llave.get(&llave(nombre)).copied(), "revisar")
    }
}

/// Tabla colonia del 911 -> polígono, alineada con `colonias`. Si `ruta` existe manda su contenido y no se
/// toca; si no, se escribe con la propuesta, ordenada por total descendente.
pub fn colonias_ref(
    ruta: &Path,
    colonias: &[String],
    totales: &[u32],
    asentamientos: &[Asentamiento],
) -> Res<Vec<FilaColonia>> {
    if !ruta.exists() {
        let ix = Indices::nuevo(asentamientos);
        let mut orden: Vec<usize> = (0..colonias.len())
            .filter(|&i| colonias[i] != SIN_COLONIA)
            .collect();
        orden.sort_by_key(|&i| (std::cmp::Reverse(totales[i]), &colonias[i]));
        let mut w = csv::Writer::from_path(ruta)?;
        for i in orden {
            let (a, confianza) = ix.proponer(&colonias[i]);
            w.serialize(FilaColonia {
                nombre_911: colonias[i].clone(),
                total: totales[i],
                cvegeo: a.map_or("", |a| &asentamientos[a].cvegeo).into(),
                nombre_inegi: a.map_or(String::new(), |a| normalizar(&asentamientos[a].nombre)),
                confianza: confianza.into(),
                revisado: String::new(),
            })?;
        }
        w.flush()?;
    }
    let conocidos: HashMap<&str, &Asentamiento> = asentamientos
        .iter()
        .map(|a| (a.cvegeo.as_str(), a))
        .collect();
    let mut por_nombre = HashMap::new();
    for f in csv::Reader::from_path(ruta)?.deserialize() {
        let f: FilaColonia = f?;
        let err = |msg: &str| format!("{}: '{}': {msg}", ruta.display(), f.nombre_911);
        if !["exacta", "revisar"].contains(&f.confianza.as_str()) {
            return Err(err(&format!("confianza '{}' inválida", f.confianza)).into());
        }
        if !["", "si"].contains(&f.revisado.as_str()) {
            return Err(err(&format!("revisado '{}' inválido", f.revisado)).into());
        }
        if !f.cvegeo.is_empty() {
            let Some(a) = conocidos.get(f.cvegeo.as_str()) else {
                let msg = format!(
                    "cvegeo '{}' no existe en el GeoJSON (¿Excel lo convirtió en número?)",
                    f.cvegeo
                );
                return Err(err(&msg).into());
            };
            if normalizar(&f.nombre_inegi) != normalizar(&a.nombre) {
                let msg = format!(
                    "cvegeo '{}' es '{}' en el GeoJSON, no '{}'",
                    f.cvegeo, a.nombre, f.nombre_inegi
                );
                return Err(err(&msg).into());
            }
        }
        if por_nombre.contains_key(&f.nombre_911) {
            return Err(err("nombre_911 repetido").into());
        }
        por_nombre.insert(f.nombre_911.clone(), f);
    }
    colonias
        .iter()
        .map(|c| {
            if c == SIN_COLONIA {
                return Ok(FilaColonia::default());
            }
            por_nombre
                .get(c)
                .cloned()
                .ok_or_else(|| format!("{}: falta la colonia '{c}'", ruta.display()).into())
        })
        .collect()
}

/// Junta los nombres que unen al mismo polígono en un solo id y reasigna `r.colonia`.
/// Los ids van en el orden de (nombre normalizado, cvegeo). Devuelve el catálogo de colonias.
pub fn unir(
    registros: &mut [Registro],
    nombres: &[String],
    filas: &[FilaColonia],
    asentamientos: &[Asentamiento],
) -> Vec<Colonia> {
    let por_cvegeo: HashMap<&str, &Asentamiento> = asentamientos
        .iter()
        .map(|a| (a.cvegeo.as_str(), a))
        .collect();
    let candidatas: Vec<Colonia> = nombres
        .iter()
        .zip(filas)
        .map(|(nombre, f)| match por_cvegeo.get(f.cvegeo.as_str()) {
            Some(a) if f.une() => Colonia {
                nombre: a.nombre.clone(),
                cvegeo: Some(a.cvegeo.clone()),
            },
            _ => Colonia {
                nombre: nombre.clone(),
                cvegeo: None,
            },
        })
        .collect();
    let clave = |c: &Colonia| (normalizar(&c.nombre), c.cvegeo.clone());
    let mut catalogo = candidatas.clone();
    catalogo.sort_by_cached_key(clave);
    catalogo.dedup_by_key(|c| clave(c));
    let nuevo: Vec<u16> = candidatas
        .iter()
        .map(|c| catalogo.binary_search_by_key(&clave(c), clave).unwrap() as u16)
        .collect();
    for r in registros.iter_mut() {
        r.colonia = nuevo[r.colonia as usize];
    }
    registros.sort_unstable_by_key(|r| (r.dia, r.hora, r.tipo, r.colonia));
    catalogo
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asent(cvegeo: &str, nombre: &str, tipo: &str) -> Asentamiento {
        Asentamiento {
            cvegeo: cvegeo.into(),
            nombre: nombre.into(),
            tipo: tipo.into(),
        }
    }

    fn ejemplo() -> Vec<Asentamiento> {
        vec![
            asent("1", "Pitic", "COLONIA"),
            asent("2", "Centro", "COLONIA"),
            asent("3", "Centro", "FRACCIONAMIENTO"),
            asent("4", "Los Lagos", "FRACCIONAMIENTO"),
            asent("5", "Ladrilleras", "AMPLIACIÓN"),
            asent("6", "Villa de Seris", "COLONIA"),
        ]
    }

    fn propone(nombre: &str) -> (Option<&'static str>, &'static str) {
        let a = ejemplo();
        let (i, c) = Indices::nuevo(&a).proponer(nombre);
        (i.map(|i| ["1", "2", "3", "4", "5", "6"][i]), c)
    }

    #[test]
    fn llave_quita_prefijos() {
        assert_eq!(llave("Fracc. Los Lagos"), "LAGOS");
        assert_eq!(llave("  de la  "), "");
        assert_eq!(llave("Villa de Seris-Norte"), "VILLASERISNORTE");
    }

    #[test]
    fn propuestas() {
        assert_eq!(propone("PITIC"), (Some("1"), "exacta"));
        assert_eq!(propone("CENTRO"), (Some("2"), "revisar")); // repetido: el de mayor área
        assert_eq!(propone("FRACC LAGOS"), (Some("4"), "revisar"));
        assert_eq!(propone("AMPLIACION LADRILLERAS"), (Some("5"), "revisar"));
        assert_eq!(propone("VILLA DE SERIS"), (Some("6"), "exacta"));
        assert_eq!(propone("VILLA DE SERIS NORTE"), (None, "revisar"));
        assert_eq!(propone("VILLA DE SERIS SUR"), (None, "revisar"));
        assert_eq!(propone("DE LA"), (None, "revisar"));
    }

    fn temp(nombre: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("ctrl_h_{nombre}_{}.csv", std::process::id()))
    }

    fn nombres(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn colonias_ref_crea_y_respeta_el_archivo() {
        let ruta = temp("col_manda");
        let _ = std::fs::remove_file(&ruta);
        let n = nombres(&["CENTRO", "PITIC", SIN_COLONIA, "ZZ"]);
        let t = [5, 9, 100, 1];
        let a = ejemplo();
        let filas = colonias_ref(&ruta, &n, &t, &a).unwrap();
        let texto = std::fs::read_to_string(&ruta).unwrap();
        assert!(!texto.contains(SIN_COLONIA));
        assert!(texto.starts_with("nombre_911,total,cvegeo,nombre_inegi,confianza,revisado"));
        assert!(texto.contains("\nPITIC,9,1,PITIC,exacta,\n")); // primero: más llamadas
        assert!(filas[2].nombre_911.is_empty() && !filas[2].une());
        assert_eq!(
            (filas[0].cvegeo.as_str(), filas[0].confianza.as_str()),
            ("2", "revisar")
        );
        assert!(filas[3].cvegeo.is_empty());
        // El archivo manda: una edición a mano se conserva y los bytes no cambian
        let editado = texto.replace("CENTRO,5,2,CENTRO,revisar,", "CENTRO,5,3,CENTRO,revisar,si");
        std::fs::write(&ruta, &editado).unwrap();
        let filas = colonias_ref(&ruta, &n, &t, &[]);
        assert!(filas.is_err()); // sin asentamientos el cvegeo no existe
        let filas = colonias_ref(&ruta, &n, &t, &a).unwrap();
        assert_eq!(filas[0].cvegeo, "3");
        assert_eq!(std::fs::read_to_string(&ruta).unwrap(), editado);
        std::fs::remove_file(&ruta).unwrap();
    }

    #[test]
    fn colonias_ref_valida() {
        let ruta = temp("col_valida");
        let a = ejemplo();
        let n = nombres(&["PITIC"]);
        let cab = "nombre_911,total,cvegeo,nombre_inegi,confianza,revisado\n";
        let prueba = |cuerpo: &str, esperado: &str| {
            std::fs::write(&ruta, format!("{cab}{cuerpo}")).unwrap();
            let e = colonias_ref(&ruta, &n, &[1], &a).unwrap_err().to_string();
            assert!(e.contains(esperado), "{e}");
        };
        prueba("OTRA,1,,,revisar,\n", "falta la colonia 'PITIC'");
        prueba(
            "PITIC,1,1,PITIC,exacta,\nPITIC,1,1,PITIC,exacta,\n",
            "repetido",
        );
        prueba("PITIC,1,1,PITIC,quizas,\n", "confianza");
        prueba("PITIC,1,1,PITIC,exacta,tal vez\n", "revisado");
        prueba("PITIC,1,9,PITIC,exacta,\n", "Excel");
        prueba("PITIC,1,2,PITIC,exacta,\n", "es 'Centro'");
        std::fs::remove_file(&ruta).unwrap();
    }

    #[test]
    fn fila_une_solo_si_esta_resuelta() {
        let fila = |cvegeo: &str, confianza: &str, revisado: &str| FilaColonia {
            cvegeo: cvegeo.into(),
            confianza: confianza.into(),
            revisado: revisado.into(),
            ..Default::default()
        };
        assert!(fila("1", "exacta", "").une());
        assert!(!fila("1", "revisar", "").une());
        assert!(fila("1", "revisar", "si").une());
        assert!(!fila("", "revisar", "si").une() && fila("", "revisar", "si").resuelta());
    }

    #[test]
    fn unir_junta_nombres_en_un_id() {
        let a = ejemplo();
        let n = nombres(&["CENTRO", "CENTRO 2", "OTRA", "PITIC"]);
        let fila = |cvegeo: &str, revisado: &str| FilaColonia {
            cvegeo: cvegeo.into(),
            confianza: "revisar".into(),
            revisado: revisado.into(),
            ..Default::default()
        };
        let filas = [
            fila("2", "si"),
            fila("2", "si"),
            fila("", ""),
            fila("1", ""),
        ];
        let reg = |dia, colonia| Registro {
            dia,
            hora: 0,
            categoria: 0,
            tipo: 0,
            colonia,
        };
        let mut r = vec![reg(0, 3), reg(0, 1), reg(1, 0), reg(1, 2)];
        let cat = unir(&mut r, &n, &filas, &a);
        // Pitic sin aprobar conserva su nombre del 911 y no tiene polígono
        let nombres_cat: Vec<_> = cat
            .iter()
            .map(|c| (c.nombre.as_str(), c.cvegeo.as_deref()))
            .collect();
        assert_eq!(
            nombres_cat,
            [("Centro", Some("2")), ("OTRA", None), ("PITIC", None)]
        );
        assert_eq!(r.len(), 4);
        let ids: Vec<_> = r.iter().map(|r| (r.dia, r.colonia)).collect();
        assert_eq!(ids, [(0, 0), (0, 2), (1, 0), (1, 1)]);
    }
}
