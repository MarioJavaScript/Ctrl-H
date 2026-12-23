//! Ctrl-H: modelo, normalización y lectura/escritura de las llamadas al 911.
use calamine::{Data, ExcelDateTime, ExcelDateTimeType, Reader, Xlsx, open_workbook};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::error::Error;
use std::io::{Read, Write};
use std::path::Path;
use unicode_normalization::UnicodeNormalization;

mod colonias;
mod consultas;
mod lluvia;
mod servidor;
pub use colonias::*;
pub use consultas::*;
pub use lluvia::*;
pub use servidor::rutas;

pub type Res<T> = Result<T, Box<dyn Error>>;

pub const ANIOS: [u16; 8] = [2018, 2019, 2020, 2021, 2022, 2023, 2024, 2025];
pub const CATEGORIAS: [&str; 9] = [
    "tormenta",
    "transito",
    "incendio",
    "medica",
    "ruido",
    "violencia",
    "robo",
    "orden",
    "otros",
];
pub const TORMENTA: [&str; 4] = [
    "ARBOL CAIDO O POR CAER",
    "CABLES COLGANDO",
    "FALLAS DE SEMAFORO",
    "INUNDACIONES",
];
const ENCABEZADO: [&str; 4] = ["COLONIA", "TIPO DE INCIDENTE", "FECHA", "HORA"];
/// Número de serie de Excel para 2018-01-01
const SERIAL_2018: i64 = 43101;

/// Una llamada: 8 bytes en el binario, en este orden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Registro {
    pub dia: u16,
    pub hora: u8,
    pub categoria: u8,
    pub tipo: u16,
    pub colonia: u16,
}

#[derive(Serialize, Deserialize)]
pub struct Catalogo {
    pub colonias: Vec<Colonia>,
    pub tipos: Vec<String>,
    pub categorias: Vec<String>,
}

pub struct Lectura {
    pub registros: Vec<Registro>,
    pub colonias: Vec<String>,
    pub tipos: Vec<String>,
    pub por_anio: Vec<(u16, usize)>,
    pub vacias: usize,
}

/// NFKD, solo ASCII, mayúsculas, espacios simples.
pub fn normalizar(s: &str) -> String {
    let ascii: String = s.nfkd().filter(char::is_ascii).collect();
    ascii
        .to_uppercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// (año, mes, día) de un día contado desde 2018-01-01.
pub fn fecha(dia: u16) -> (u16, u8, u8) {
    let serial = ExcelDateTime::new(
        SERIAL_2018 as f64 + dia as f64,
        ExcelDateTimeType::DateTime,
        false,
    );
    let (a, m, d, ..) = serial.to_ymd_hms_milli();
    (a, m, d)
}

/// Asigna ids a nombres normalizados; guarda en caché el texto crudo para no normalizar 2 M de veces.
#[derive(Default)]
struct Interner {
    crudo: HashMap<String, u32>,
    norm: HashMap<String, u32>,
    nombres: Vec<String>,
}

impl Interner {
    fn id(&mut self, s: &str) -> u32 {
        if let Some(&i) = self.crudo.get(s) {
            return i;
        }
        let n = normalizar(s);
        let i = *self.norm.entry(n.clone()).or_insert_with(|| {
            self.nombres.push(n);
            self.nombres.len() as u32 - 1
        });
        self.crudo.insert(s.to_string(), i);
        i
    }

    /// Nombres en orden alfabético y la tabla id provisional -> posición final.
    fn ordenar(self) -> Res<(Vec<String>, Vec<u16>)> {
        u16::try_from(self.nombres.len())?;
        let mut orden: Vec<usize> = (0..self.nombres.len()).collect();
        orden.sort_by(|&a, &b| self.nombres[a].cmp(&self.nombres[b]));
        let mut remap = vec![0u16; orden.len()];
        for (nuevo, &viejo) in orden.iter().enumerate() {
            remap[viejo] = nuevo as u16;
        }
        Ok((
            orden.iter().map(|&i| self.nombres[i].clone()).collect(),
            remap,
        ))
    }
}

/// Entero no negativo desde una celda numérica (o texto numérico si `texto`).
fn entero(d: &Data, texto: bool) -> Option<i64> {
    let f = match d {
        Data::Int(i) => return Some(*i),
        Data::Float(f) => *f,
        Data::DateTime(f) => f.as_f64(),
        Data::String(s) if texto => return s.trim().parse().ok(),
        _ => return None,
    };
    (f.fract() == 0.0).then_some(f as i64)
}

/// Lee las 8 hojas, valida y normaliza. Los registros salen ordenados por día y hora; categoria = 0.
pub fn leer_excel(ruta: &Path) -> Res<Lectura> {
    let mut libro: Xlsx<_> = open_workbook(ruta)?;
    let esperadas: Vec<String> = ANIOS.iter().map(u16::to_string).collect();
    if libro.sheet_names() != esperadas {
        return Err(format!("hojas {:?}, se esperaba {esperadas:?}", libro.sheet_names()).into());
    }
    let (mut colonias, mut tipos) = (Interner::default(), Interner::default());
    let (mut registros, mut por_anio, mut vacias) = (Vec::new(), Vec::new(), 0);

    for anio in ANIOS {
        let hoja = anio.to_string();
        let rango = libro.worksheet_range(&hoja)?;
        if rango.start() != Some((0, 0)) {
            return Err(format!("hoja {hoja}: los datos no empiezan en A1").into());
        }
        let mut filas = rango.rows();
        let enc: Vec<&Data> = filas
            .next()
            .ok_or(format!("hoja {hoja}: vacía"))?
            .iter()
            .collect();
        if enc.len() < 4 || (0..4).any(|i| enc[i] != &Data::String(ENCABEZADO[i].into())) {
            return Err(format!("hoja {hoja}: encabezado inesperado {enc:?}").into());
        }
        let antes = registros.len();
        for (i, f) in filas.enumerate() {
            let n = i + 2;
            let err = |msg: &str| format!("hoja {hoja}, fila {n}: {msg}");
            let celda = |c: usize| f.get(c).unwrap_or(&Data::Empty);
            if (1..4).all(|c| celda(c) == &Data::Empty) {
                vacias += 1;
                continue;
            }
            let (Data::String(col), Data::String(tipo)) = (celda(0), celda(1)) else {
                return Err(err("colonia o tipo no es texto").into());
            };
            let serial = entero(celda(2), false).ok_or_else(|| err("fecha no entera"))?;
            let hora = entero(celda(3), true).filter(|h| (0..24).contains(h));
            let hora = hora.ok_or_else(|| err("hora fuera de 0-23"))? as u8;
            let dia = serial - SERIAL_2018;
            if !(0..=u16::MAX as i64).contains(&dia) || fecha(dia as u16).0 != anio {
                return Err(err(&format!("fecha {serial} no es del año {anio}")).into());
            }
            let (c, t) = (colonias.id(col), tipos.id(tipo));
            registros.push(Registro {
                dia: dia as u16,
                hora,
                categoria: 0,
                tipo: t as u16,
                colonia: c as u16,
            });
        }
        por_anio.push((anio, registros.len() - antes));
    }
    // Los ids provisionales caben en u16 (se verifica en ordenar); se reasignan al orden alfabético.
    let (colonias, rc) = colonias.ordenar()?;
    let (tipos, rt) = tipos.ordenar()?;
    for r in &mut registros {
        r.colonia = rc[r.colonia as usize];
        r.tipo = rt[r.tipo as usize];
    }
    registros.sort_unstable_by_key(|r| (r.dia, r.hora, r.tipo, r.colonia));
    Ok(Lectura {
        registros,
        colonias,
        tipos,
        por_anio,
        vacias,
    })
}

/// Llamadas por cada valor de `clave` (que debe ser menor que `n`).
pub fn totales_por(
    registros: &[Registro],
    n: usize,
    clave: impl Fn(&Registro) -> usize,
) -> Vec<u32> {
    let mut t = vec![0; n];
    registros.iter().for_each(|r| t[clave(r)] += 1);
    t
}

/// Repeticiones después de la primera, sobre registros ordenados.
pub fn duplicados(registros: &[Registro]) -> usize {
    registros.windows(2).filter(|w| w[0] == w[1]).count()
}

pub fn escribir_bin(w: &mut impl Write, registros: &[Registro]) -> Res<()> {
    for r in registros {
        let [d0, d1] = r.dia.to_le_bytes();
        let [t0, t1] = r.tipo.to_le_bytes();
        let [c0, c1] = r.colonia.to_le_bytes();
        w.write_all(&[d0, d1, r.hora, r.categoria, t0, t1, c0, c1])?;
    }
    Ok(w.flush()?)
}

pub fn leer_bin(r: &mut impl Read) -> Res<Vec<Registro>> {
    let mut bytes = Vec::new();
    r.read_to_end(&mut bytes)?;
    if bytes.len() % 8 != 0 {
        return Err(format!("binario de {} bytes: no es múltiplo de 8", bytes.len()).into());
    }
    let (trozos, _) = bytes.as_chunks::<8>();
    Ok(trozos
        .iter()
        .map(|b| Registro {
            dia: u16::from_le_bytes([b[0], b[1]]),
            hora: b[2],
            categoria: b[3],
            tipo: u16::from_le_bytes([b[4], b[5]]),
            colonia: u16::from_le_bytes([b[6], b[7]]),
        })
        .collect())
}

#[derive(Serialize, Deserialize)]
struct FilaTipo {
    tipo: String,
    categoria: String,
    total: u32,
}

/// Categoría (índice en CATEGORIAS) de cada tipo. Si `ruta` existe manda su contenido y no se toca;
/// si no, se escribe con la propuesta, ordenada por total descendente.
pub fn tipos_ref(ruta: &Path, tipos: &[String], totales: &[u32]) -> Res<Vec<u8>> {
    let idx = |c: &str| CATEGORIAS.iter().position(|&x| x == c).map(|i| i as u8);
    if !ruta.exists() {
        let mut orden: Vec<usize> = (0..tipos.len()).collect();
        orden.sort_by_key(|&i| (std::cmp::Reverse(totales[i]), &tipos[i]));
        let mut w = csv::Writer::from_path(ruta)?;
        for i in orden {
            let categoria = CATEGORIAS[proponer(&tipos[i]) as usize].to_string();
            w.serialize(FilaTipo {
                tipo: tipos[i].clone(),
                categoria,
                total: totales[i],
            })?;
        }
        w.flush()?;
    }
    let mut por_tipo = HashMap::new();
    for f in csv::Reader::from_path(ruta)?.deserialize() {
        let f: FilaTipo = f?;
        let c = idx(&f.categoria).ok_or_else(|| {
            format!(
                "{}: categoría inválida '{}' para '{}'",
                ruta.display(),
                f.categoria,
                f.tipo
            )
        })?;
        por_tipo.insert(f.tipo, c);
    }
    tipos
        .iter()
        .map(|t| {
            por_tipo
                .get(t)
                .copied()
                .ok_or_else(|| format!("{}: falta el tipo '{t}'", ruta.display()).into())
        })
        .collect()
}

/// Reglas en orden: gana la primera que coincide. Las sensibles (violencia, medica) van antes que
/// las que podrían "taparlas". Cada clave busca al inicio de una palabra; "^" = inicio del nombre,
/// "=" = nombre exacto. Lo que no coincide con nada es "otros".
const REGLAS: [(&str, &str); 12] = [
    ("robo", "ROBO|ROBADO|VEHICULO RECUPERADO"),
    ("medica", "SUICID|ABORTO|MORDEDURA|PONZONA|PICADURA"),
    (
        "otros",
        "ANIMAL|FAUNA|ENJAMBRE|ABEJAS|FENOMENOS NATURALES|HURACANES|LOCALIDADES|^LLAMADA",
    ),
    (
        "orden",
        "BOMBA|SEGURIDAD NACIONAL|TOMA DE INSTALACIONES|VEHICULO SOSPECHOSO|VEHICULO EN HUIDA",
    ),
    (
        "violencia",
        "VIOLENCIA|VIOLACION|SEXUAL|PUDOR|ESTUPRO|EXHIBICIONISTA|ACOSO|HOSTIGAMIENTO|AGRESI|\
         RINA|PELEA|ARMA|PROYECTIL|CARTUCHO|CONTUS|GOLPES|HOMICIDIO|AMENAZA|PRIVACION|\
         SECUESTRO|SUSTRACCION|MENOR|ADOLESCENTE|EXTRAVIAD|NO LOCALIZADA|PERSONA LOCALIZADA|\
         DESAPAREC|ABANDONO DE PERSONA|PERSONA ABANDONADA|MALTRATO|NEGLIGENCIA|EXPLOTACION|\
         TRATA|TRAFICO DE PERSONAS|DISCRIMINACION|RESTRICCION|BOTON DE|INTEGRIDAD PERSONAL",
    ),
    (
        "medica",
        "FALLECID|MUERT|CADAVER|CUERPO|FETO|RESTOS HUMANOS|FOSA|ORGANOS|TLM|ESTADO DE CHOQUE|\
         PARO CARDIO",
    ),
    (
        "incendio",
        "INCENDIO|QUEMA |EXPLOS|CORTO CIRCUITO|CORTOCIRCUITO|FALLA ELECTRICA|FUGA DE GAS|\
         FUGAS DE GAS|OLOR A GAS|GAS NATURAL|GASES|MATERIALES PELIGROSOS|\
         SUSTANCIAS PELIGROSAS|SUSTANCIAS QUIMICAS|TRANSFORMADOR",
    ),
    (
        "transito",
        "ACCIDENTE |CHOQUE |ATROPELL|VOLCADURA|TRANSITO|VEHICULO|CONDUCTOR|ARRANCONES|VIAL |\
         SEMAFORO|MOTOCICLISTA|CICLISTA|PLACA",
    ),
    (
        "ruido",
        "RUIDO|FIESTA|MUSICA|COHETES|PIROTECNIA|FUEGOS ARTIFICIALES",
    ),
    (
        "medica",
        "LESION|URGENCIA|ENFERMEDAD|INCONSCIENTE|RESPIRATORI|CARDI|INFARTO|CONVULSION|DOLOR|\
         DIABETES|DESHIDRATACION|HIPOGLUCEMIA|EMBARAZ|PARTO|HEMORRAGIA|FRACTUR|TRAUMATISMO|\
         QUEMADURAS|AMPUTACION|ASFIXIA|AHOGAMIENTO|ATRAGANTAMIENTO|HIPOTERMIA|GOLPE DE CALOR|\
         ELECTROCUTAD|ENVENENAMIENTO|INTOXICACION|SOBREDOSIS|EPIDEMIA|MEDIC|CRISIS|TRASTORNO|\
         MENTAL|PERSONA TIRADA|PERSONA TENDIDA|PERSONA ATRAPADA|PERSONA PRENSADA|=CAIDA",
    ),
    (
        "robo",
        "EXTORSION|FRAUDE|ABUSO DE CONFIANZA|^DANO A PROPIEDAD|^DANOS A PROPIEDAD|PATRIMONIO|\
         ALLANAMIENTO|DESPOJO|INVASION|FALSO",
    ),
    (
        "orden",
        "ORDEN PUBLICO|DISTURBIO|SOSPECHOS|DETENID|DETENCION|ALARMA|RONDIN|\
         ASOCIACION DELICTUOSA|NARCO|DROG|ESTUPEFACIENTE|ALCOHOL|CONSUMO|BLOQUEO|\
         MANIFESTACION|MITIN|MOTIN|CONCENTRACION|SEGURIDAD|ABUSO DE AUTORIDAD|FUGA DE REOS|\
         GRAFITI|COMERCIO INFORMAL|NECESIDADES|NEGANDOSE|ACTITUD INUSUAL|^DANO A BIENES",
    ),
];

fn coincide(s: &str, clave: &str) -> bool {
    match clave.split_at(1) {
        ("=", k) => s == format!(" {k} "),
        ("^", k) => s.starts_with(&format!(" {k}")),
        _ => s.contains(&format!(" {clave}")),
    }
}

/// Propuesta de categoría (índice en CATEGORIAS) por palabras clave. Lo sensible gana en caso de duda.
pub fn proponer(tipo: &str) -> u8 {
    if TORMENTA.contains(&tipo) {
        return 0;
    }
    let palabras: String = tipo
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    let s = format!(
        " {} ",
        palabras.split_whitespace().collect::<Vec<_>>().join(" ")
    );
    let cat = REGLAS
        .iter()
        .find(|(_, claves)| claves.split('|').any(|k| coincide(&s, k)))
        .map_or("otros", |r| r.0);
    CATEGORIAS.iter().position(|c| *c == cat).unwrap() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normaliza() {
        assert_eq!(
            normalizar("  Cañón   de  la Ñ-ñandú "),
            "CANON DE LA N-NANDU"
        );
        assert_eq!(normalizar("ÁRBOL caído"), "ARBOL CAIDO");
        assert_eq!(normalizar("Ａ１ ½"), "A1 12");
    }

    #[test]
    fn fechas() {
        assert_eq!(fecha(0), (2018, 1, 1));
        assert_eq!(fecha(1520), (2022, 3, 1));
        assert_eq!(fecha(2191), (2024, 1, 1));
        assert_eq!(fecha(2250), (2024, 2, 29));
    }

    fn reg(dia: u16, hora: u8, categoria: u8, tipo: u16, colonia: u16) -> Registro {
        Registro {
            dia,
            hora,
            categoria,
            tipo,
            colonia,
        }
    }

    fn ejemplo() -> Vec<Registro> {
        vec![
            reg(0, 0, 0, 0, 0),
            reg(0x0102, 23, 8, 0x0304, 0x0506),
            reg(3000, 7, 5, 473, 2223),
        ]
    }

    #[test]
    fn binario_ida_y_vuelta() {
        let mut buf = Vec::new();
        escribir_bin(&mut buf, &ejemplo()).unwrap();
        assert_eq!(buf.len(), 8 * 3);
        assert_eq!(&buf[8..16], &[2, 1, 23, 8, 4, 3, 6, 5]);
        assert_eq!(leer_bin(&mut buf.as_slice()).unwrap(), ejemplo());
        assert!(leer_bin(&mut &buf[..9]).is_err());
    }

    #[test]
    fn duplicados_cuenta_repeticiones() {
        let r = ejemplo()[0];
        assert_eq!(duplicados(&[r, r, r, ejemplo()[1]]), 2);
    }

    #[test]
    fn propuesta_no_esconde_lo_sensible() {
        let cat = |t| CATEGORIAS[proponer(t) as usize];
        assert_eq!(cat("INUNDACIONES"), "tormenta");
        assert_eq!(cat("OTRAS ALARMAS DE EMERGENCIAS ACTIVADAS"), "orden"); // ALARMA no es ARMA
        assert_eq!(cat("ROBO A NEGOCIO CON VIOLENCIA"), "robo");
        assert_eq!(cat("VIOLENCIA FAMILIAR"), "violencia");
        assert_eq!(cat("AMENAZA DE SUICIDIO"), "medica");
        assert_eq!(cat("PERSONA(S) FALLECIDA(S) POR ARMA BLANCA"), "violencia");
        assert_eq!(cat("CAIDA DE POSTE"), "otros");
        assert_eq!(cat("CAIDA"), "medica");
    }

    #[test]
    fn tipos_ref_respeta_el_archivo() {
        let ruta = std::env::temp_dir().join(format!("ctrl_h_tipos_{}.csv", std::process::id()));
        let _ = std::fs::remove_file(&ruta);
        let tipos = vec!["INUNDACIONES".to_string(), "RUIDO EXCESIVO".to_string()];
        assert_eq!(tipos_ref(&ruta, &tipos, &[1, 5]).unwrap(), [0, 4]);
        // El archivo manda: una categoría cambiada a mano se conserva
        let texto = std::fs::read_to_string(&ruta)
            .unwrap()
            .replace("RUIDO EXCESIVO,ruido", "RUIDO EXCESIVO,orden");
        std::fs::write(&ruta, texto).unwrap();
        assert_eq!(tipos_ref(&ruta, &tipos, &[1, 5]).unwrap(), [0, 7]);
        // Falta un tipo o categoría inválida: error
        assert!(tipos_ref(&ruta, &["NUEVO".to_string()], &[1]).is_err());
        std::fs::write(&ruta, "tipo,categoria,total\nNUEVO,inventada,1\n").unwrap();
        assert!(tipos_ref(&ruta, &["NUEVO".to_string()], &[1]).is_err());
        std::fs::remove_file(&ruta).unwrap();
    }
}
