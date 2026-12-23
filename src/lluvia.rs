//! Lluvia por hora para toda la ciudad. El índice de cada serie son las horas desde 2018-01-01T00.
//!
//! Los dos archivos crudos se bajaron el 2026-12-23:
//! - data/raw/lluvia.json (Open-Meteo, estimación de un modelo):
//!   https://archive-api.open-meteo.com/v1/archive?latitude=29.07&longitude=-110.96&start_date=2018-01-01&end_date=2025-12-31&hourly=precipitation&timezone=America/Hermosillo
//! - data/raw/aeropuerto.csv (reportes METAR de MMHO, Iowa Environmental Mesonet), un año a la vez
//!   (AÑO de 2018 a 2025), unidos con un solo encabezado:
//!   https://mesonet.agron.iastate.edu/cgi-bin/request/asos.py?station=MMHO&data=wxcodes&year1=AÑO&month1=1&day1=1&year2=AÑO+1&month2=1&day2=1&tz=America/Hermosillo&format=onlycomma&missing=empty&report_type=3&report_type=4
use crate::{Res, fecha};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

const URL_OPEN_METEO: &str = "https://archive-api.open-meteo.com/v1/archive?latitude=29.07&longitude=-110.96&start_date=2018-01-01&end_date=2025-12-31&hourly=precipitation&timezone=America/Hermosillo";
const URL_AEROPUERTO: &str = "https://mesonet.agron.iastate.edu/cgi-bin/request/asos.py?station=MMHO&data=wxcodes&year1=AÑO&month1=1&day1=1&year2=AÑO+1&month2=1&day2=1&tz=America/Hermosillo&format=onlycomma&missing=empty&report_type=3&report_type=4 (un año a la vez, unidos con un solo encabezado)";

/// Horas secas, todas con reporte, que deben preceder a un episodio.
pub const SECO_ANTES: usize = 12;
/// Horas antes y después del inicio que se miran en cada episodio.
pub const VENTANA: (usize, usize) = (3, 8);

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Lluvia {
    /// Milímetros caídos en cada hora según Open-Meteo.
    pub mm: Vec<f64>,
    /// Lluvia reportada en el aeropuerto; None = ningún reporte en esa hora.
    pub aeropuerto: Vec<Option<bool>>,
}

impl Lluvia {
    /// Serie de `horas` horas sin ningún dato del aeropuerto.
    pub(crate) fn vacia(horas: usize) -> Lluvia {
        Lluvia {
            mm: vec![0.0; horas],
            aeropuerto: vec![None; horas],
        }
    }

    pub fn recortar(&mut self, horas: usize) -> Res<()> {
        if self.mm.len() < horas || self.aeropuerto.len() < horas {
            return Err("la lluvia termina antes que las llamadas".into());
        }
        self.mm.truncate(horas);
        self.aeropuerto.truncate(horas);
        Ok(())
    }
}

/// ¿Alguno de los códigos METAR (separados por espacio) es lluvia en el aeropuerto?
/// Los que empiezan con VC son "en las cercanías" y no cuentan.
pub fn es_lluvia(codigos: &str) -> bool {
    codigos
        .split_whitespace()
        .any(|c| !c.starts_with("VC") && ["TS", "RA", "DZ", "GR"].iter().any(|x| c.contains(x)))
}

fn leer_crudo(ruta: &Path, url: &str) -> Res<String> {
    std::fs::read_to_string(ruta)
        .map_err(|e| format!("{}: {e}. Se baja de {url}", ruta.display()).into())
}

#[derive(Deserialize)]
struct OpenMeteo {
    hourly_units: Unidades,
    hourly: PorHora,
}

#[derive(Deserialize)]
struct Unidades {
    precipitation: String,
}

#[derive(Deserialize)]
struct PorHora {
    time: Vec<String>,
    precipitation: Vec<Option<f64>>,
}

/// Valida y alinea: la marca H de Open-Meteo es lo caído en la hora anterior, así que va en H-1.
fn leer_open_meteo(texto: &str) -> Res<Vec<f64>> {
    let o: OpenMeteo = serde_json::from_str(texto)?;
    let (marcas, valores) = (o.hourly.time, o.hourly.precipitation);
    if o.hourly_units.precipitation != "mm" {
        return Err(format!(
            "unidades '{}', se esperaba mm",
            o.hourly_units.precipitation
        )
        .into());
    }
    if marcas.is_empty() || marcas.len() != valores.len() {
        return Err("'time' y 'precipitation' vacíos o de distinto largo".into());
    }
    for (i, marca) in marcas.iter().enumerate() {
        let (a, m, d) = fecha(u16::try_from(i / 24)?);
        let esperada = format!("{a:04}-{m:02}-{d:02}T{:02}:00", i % 24);
        if *marca != esperada {
            return Err(format!("marca {i} es '{marca}', se esperaba '{esperada}'").into());
        }
    }
    let mm: Option<Vec<f64>> = valores.into_iter().skip(1).collect();
    mm.ok_or_else(|| "hay valores nulos".into())
}

/// Lluvia por hora de los primeros `dias` días, según los reportes del aeropuerto.
fn leer_aeropuerto(texto: &str, dias: usize) -> Res<Vec<Option<bool>>> {
    let indice: HashMap<String, usize> = (0..dias)
        .map(|i| {
            let (a, m, d) = fecha(i as u16);
            (format!("{a:04}-{m:02}-{d:02}"), i)
        })
        .collect();
    let mut csv = csv::Reader::from_reader(texto.as_bytes());
    if csv.headers()? != ["station", "valid", "wxcodes"].as_slice() {
        return Err("encabezado inesperado, se esperaba station,valid,wxcodes".into());
    }
    let mut horas = vec![None; dias * 24];
    for (i, fila) in csv.records().enumerate() {
        let fila = fila?;
        let hora = fila[1].split_once(' ').and_then(|(f, h)| {
            let h: usize = h.split_once(':')?.0.parse().ok().filter(|h| *h < 24)?;
            Some(indice.get(f)? * 24 + h)
        });
        let (true, Some(hora)) = (&fila[0] == "MMHO", hora) else {
            return Err(format!("fila {}: estación o fecha inesperada {fila:?}", i + 2).into());
        };
        horas[hora] = Some(horas[hora] == Some(true) || es_lluvia(&fila[2]));
    }
    Ok(horas)
}

/// Lee y valida los dos archivos crudos.
pub fn leer_lluvia(open_meteo: &Path, aeropuerto: &Path) -> Res<Lluvia> {
    let en = |ruta: &Path, e| format!("{}: {e}", ruta.display());
    let crudo_om = leer_crudo(open_meteo, URL_OPEN_METEO)?;
    let crudo_aero = leer_crudo(aeropuerto, URL_AEROPUERTO)?;
    let mm = leer_open_meteo(&crudo_om).map_err(|e| en(open_meteo, e))?;
    let dias = (mm.len() + 1).div_ceil(24);
    let aeropuerto = leer_aeropuerto(&crudo_aero, dias).map_err(|e| en(aeropuerto, e))?;
    Ok(Lluvia { mm, aeropuerto })
}

/// Primera hora del episodio de lluvia que precede al pico: la hora con lluvia más reciente entre
/// pico-3 y pico, y de ahí hacia atrás tolerando huecos de una hora sin lluvia confirmada.
pub(crate) fn inicio_episodio(aeropuerto: &[Option<bool>], pico: usize) -> Option<usize> {
    let llueve = |i: &usize| aeropuerto[*i] == Some(true);
    let mut inicio = (pico.saturating_sub(3)..=pico).rev().find(llueve)?;
    while let Some(antes) = (1..=2).filter_map(|k| inicio.checked_sub(k)).find(llueve) {
        inicio = antes;
    }
    Some(inicio)
}

/// Horas de `desde..hasta` en que empieza a llover tras SECO_ANTES horas secas y con reporte,
/// y cuya VENTANA cabe completa en el periodo.
pub(crate) fn inicios_secos(aeropuerto: &[Option<bool>], desde: usize, hasta: usize) -> Vec<usize> {
    (desde + SECO_ANTES..hasta.saturating_sub(VENTANA.1))
        .filter(|&i| {
            aeropuerto[i] == Some(true)
                && aeropuerto[i - SECO_ANTES..i]
                    .iter()
                    .all(|&x| x == Some(false))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codigos() {
        for si in ["-RA", "+TSRAGR", "TS", "-DZ", "BR RA", "VCSH +SHRA", "RAGR"] {
            assert!(es_lluvia(si), "{si}");
        }
        for no in ["", "VCTS", "VCSH", "BLDU", "FG HZ"] {
            assert!(!es_lluvia(no), "{no}");
        }
    }

    /// 's' seco, 'l' lluvia, '?' sin reporte.
    fn serie(s: &str) -> Vec<Option<bool>> {
        s.chars().map(|c| (c != '?').then_some(c == 'l')).collect()
    }

    #[test]
    fn episodio_hacia_atras() {
        let a = serie("lsslslllssss");
        assert_eq!(inicio_episodio(&a, 7), Some(3)); // hueco de una hora sí, de dos no
        assert_eq!(inicio_episodio(&a, 10), Some(3)); // última lluvia en pico-3
        assert_eq!(inicio_episodio(&a, 11), None);
        assert_eq!(inicio_episodio(&a, 0), Some(0));
        assert_eq!(inicio_episodio(&serie("l?l"), 2), Some(0));
    }

    #[test]
    fn sin_reporte_no_es_seco() {
        let caso = |previas: &str| {
            let a = serie(&format!("{previas}lssssssss"));
            inicios_secos(&a, 0, a.len())
        };
        assert_eq!(caso("ssssssssssss"), [12]);
        assert!(caso("sssss?ssssss").is_empty());
        assert!(caso("lsssssssssss").is_empty());
        // La ventana no cabe: falta una hora al final
        let a = serie("sssssssssssslsssssss");
        assert!(inicios_secos(&a, 0, a.len()).is_empty());
    }
}
