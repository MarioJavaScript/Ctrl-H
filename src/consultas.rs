//! Consultas sobre las llamadas en memoria. La regla de privacidad vive AQUÍ, no en las rutas.
use crate::{
    CATEGORIAS, Catalogo, Lluvia, Registro, Res, SECO_ANTES, TORMENTA, VENTANA, fecha,
    inicio_episodio, inicios_secos, leer_bin,
};
use serde::Serialize;
use std::cmp::Reverse;
use std::path::Path;

/// Categorías que por colonia solo salen por mes completo y nunca con 1 a 4 llamadas.
pub const SENSIBLES: [&str; 2] = ["medica", "violencia"];
const CAT_TORMENTA: u8 = 0;
/// Último día comparable: el catálogo del 911 cambió en septiembre de 2025.
pub const COMPARABLE_HASTA: (u16, u8, u8) = (2025, 8, 31);

fn sensible(cat: u8) -> bool {
    SENSIBLES.contains(&CATEGORIAS[cat as usize])
}

/// None = no se puede publicar (celda mensual de una colonia con 1 a 4 llamadas sensibles).
fn publicar(n: u32, protegida: bool) -> Option<u32> {
    (!protegida || !(1..=4).contains(&n)).then_some(n)
}

fn excluidas(excluye: bool) -> Vec<&'static str> {
    if excluye { SENSIBLES.to_vec() } else { vec![] }
}

fn dias_del_mes(a: u16, m: u8) -> u8 {
    match m {
        4 | 6 | 9 | 11 => 30,
        2 if a.is_multiple_of(4) && (!a.is_multiple_of(100) || a.is_multiple_of(400)) => 29,
        2 => 28,
        _ => 31,
    }
}

fn texto((a, m, d): (u16, u8, u8)) -> String {
    format!("{a:04}-{m:02}-{d:02}")
}

fn redondear(x: f64, decimales: i32) -> f64 {
    let f = 10f64.powi(decimales);
    (x * f).round() / f
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Grano {
    Dia,
    Mes,
}

#[derive(Debug, Serialize)]
pub struct Mapa {
    pub total: u32,
    pub sin_poligono: u32,
    pub excluye: Vec<&'static str>,
    pub colonias: Vec<CeldaMapa>,
}

#[derive(Debug, Serialize)]
pub struct CeldaMapa {
    pub id: usize,
    pub n: u32,
    pub meses_ocultos: u32,
}

#[derive(Debug, Serialize)]
pub struct Serie {
    pub grano: &'static str,
    pub inicio: String,
    pub excluye: Vec<&'static str>,
    pub valores: Vec<Option<u32>>,
}

#[derive(Debug, Serialize)]
pub struct DiaTormenta {
    pub fecha: String,
    pub total: u32,
}

/// Llamadas de tormenta de un día, en una colonia o en toda la ciudad.
#[derive(Debug, Default, Clone, Serialize)]
pub struct Detalle {
    pub total: u32,
    pub normal: f64,
    pub veces: Option<f64>,
    pub horas: [u32; 24],
    pub tipos: [u32; 4],
}

impl Detalle {
    fn sumar(&mut self, r: &Registro, tipo: usize) {
        self.total += 1;
        self.horas[r.hora as usize] += 1;
        self.tipos[tipo] += 1;
    }

    /// Compara con el promedio diario del mismo año sin contar este día.
    fn comparar(&mut self, del_anio: u32, dias: usize) {
        let normal = match dias {
            0 | 1 => 0.0,
            _ => f64::from(del_anio - self.total) / (dias - 1) as f64,
        };
        self.veces = (normal > 0.0).then(|| redondear(f64::from(self.total) / normal, 1));
        self.normal = redondear(normal, 2);
    }
}

#[derive(Debug, Serialize)]
pub struct Tormenta {
    pub fecha: String,
    #[serde(flatten)]
    pub ciudad: Detalle,
    pub colonias: Vec<ColoniaTormenta>,
    pub lluvia: LluviaDia,
}

/// La lluvia de un día y cuánto antes del pico de llamadas empezó.
#[derive(Debug, Serialize)]
pub struct LluviaDia {
    pub mm: Vec<f64>,
    pub aeropuerto: Vec<Option<bool>>,
    pub inicio: Option<String>,
    /// Hora del día con más llamadas de tormenta (empate: la primera).
    pub pico: usize,
    pub horas_despues: Option<usize>,
}

/// Llamadas de tormenta alrededor de la hora en que empieza a llover.
#[derive(Debug, Default, Serialize)]
pub struct RespuestaLluvia {
    pub episodios: usize,
    pub seco_antes: usize,
    pub desde: String,
    pub hasta: String,
    pub horas: Vec<isize>,
    pub veces: Vec<Option<f64>>,
    pub llamadas: Vec<f64>,
    pub usual: Vec<f64>,
}

#[derive(Debug, Serialize)]
pub struct ColoniaTormenta {
    pub id: usize,
    #[serde(flatten)]
    pub detalle: Detalle,
}

/// Registros ordenados por día y catálogo. Los campos son privados: los conteos solo salen por las consultas.
pub struct Datos {
    registros: Vec<Registro>,
    catalogo: Catalogo,
    /// Fecha de cada día desde el 0 (2018-01-01) hasta el último con datos.
    fechas: Vec<(u16, u8, u8)>,
    primero: u16,
    /// Llamadas de tormenta por día.
    tormenta_dia: Vec<u32>,
    /// Posición en TORMENTA de cada tipo del catálogo.
    tipo_tormenta: Vec<Option<usize>>,
    /// Una posición por hora de cada día de `fechas`.
    lluvia: Lluvia,
    respuesta_lluvia: RespuestaLluvia,
}

impl Datos {
    /// Lee llamadas.bin, catalogo.json y lluvia.json de `build`.
    pub fn cargar(build: &Path) -> Res<Datos> {
        let leer = |nombre: &str| {
            let ruta = build.join(nombre);
            std::fs::read(&ruta)
                .map_err(|e| format!("{}: {e}. Corre antes: cargo run --bin etl", ruta.display()))
        };
        let registros = leer_bin(&mut leer("llamadas.bin")?.as_slice())?;
        let catalogo = serde_json::from_slice(&leer("catalogo.json")?)?;
        let lluvia = serde_json::from_slice(&leer("lluvia.json")?)?;
        Datos::nuevo(registros, catalogo)?.con_lluvia(lluvia)
    }

    /// Pone la lluvia y calcula una sola vez la respuesta de las llamadas.
    fn con_lluvia(mut self, lluvia: Lluvia) -> Res<Datos> {
        let horas = self.fechas.len() * 24;
        if lluvia.mm.len() != horas || lluvia.aeropuerto.len() != horas {
            return Err("lluvia.json no cuadra con las llamadas: corre de nuevo el etl".into());
        }
        self.lluvia = lluvia;
        self.respuesta_lluvia = self.calcular_respuesta();
        Ok(self)
    }

    pub fn nuevo(registros: Vec<Registro>, catalogo: Catalogo) -> Res<Datos> {
        let tipo_tormenta: Vec<Option<usize>> = catalogo
            .tipos
            .iter()
            .map(|t| TORMENTA.iter().position(|x| x == t))
            .collect();
        let valido = |r: &Registro| {
            (r.hora < 24)
                && (r.categoria as usize) < CATEGORIAS.len()
                && (r.colonia as usize) < catalogo.colonias.len()
                && (r.tipo as usize) < tipo_tormenta.len()
                && (r.categoria != CAT_TORMENTA || tipo_tormenta[r.tipo as usize].is_some())
        };
        if catalogo.categorias != CATEGORIAS
            || !registros.iter().all(valido)
            || !registros.is_sorted_by_key(|r| r.dia)
        {
            return Err("los datos no cuadran con el programa: corre de nuevo el etl".into());
        }
        let (Some(primero), Some(ultimo)) = (registros.first(), registros.last()) else {
            return Err("llamadas.bin está vacío: corre de nuevo el etl".into());
        };
        let (primero, ultimo) = (primero.dia, ultimo.dia);
        let mut tormenta_dia = vec![0; ultimo as usize + 1];
        for r in registros.iter().filter(|r| r.categoria == CAT_TORMENTA) {
            tormenta_dia[r.dia as usize] += 1;
        }
        Ok(Datos {
            lluvia: Lluvia::vacia((ultimo as usize + 1) * 24),
            respuesta_lluvia: RespuestaLluvia::default(),
            fechas: (0..=ultimo).map(fecha).collect(),
            registros,
            catalogo,
            primero,
            tormenta_dia,
            tipo_tormenta,
        })
    }

    pub fn catalogo(&self) -> &Catalogo {
        &self.catalogo
    }

    pub fn total(&self) -> usize {
        self.registros.len()
    }

    /// Primer y último día con datos.
    pub fn limites(&self) -> (u16, u16) {
        (self.primero, self.fechas.len() as u16 - 1)
    }

    pub fn texto_fecha(&self, dia: u16) -> String {
        texto(self.fechas[dia as usize])
    }

    /// Día de una fecha AAAA-MM-DD que exista y esté dentro de los datos.
    pub fn dia(&self, s: &str) -> Result<u16, String> {
        let forma = s.len() == 10
            && s.bytes().enumerate().all(|(i, b)| match i {
                4 | 7 => b == b'-',
                _ => b.is_ascii_digit(),
            });
        if !forma {
            return Err(format!("fecha mal escrita '{s}': se espera AAAA-MM-DD"));
        }
        let num = |a, b| s[a..b].parse::<u16>().unwrap_or(0);
        let (a, m, d) = (num(0, 4), num(5, 7) as u8, num(8, 10) as u8);
        if !(1..=12).contains(&m) || d == 0 || d > dias_del_mes(a, m) {
            return Err(format!("la fecha {s} no existe"));
        }
        let (primero, ultimo) = self.limites();
        match self.fechas.binary_search(&(a, m, d)) {
            Ok(i) if i >= primero as usize => Ok(i as u16),
            _ => Err(format!(
                "la fecha {s} está fuera del rango de datos ({} a {})",
                self.texto_fecha(primero),
                self.texto_fecha(ultimo)
            )),
        }
    }

    /// Registros de los días `desde..=hasta`.
    fn entre(&self, desde: u16, hasta: u16) -> &[Registro] {
        let a = self.registros.partition_point(|r| r.dia < desde);
        let b = self.registros.partition_point(|r| r.dia <= hasta);
        &self.registros[a..b.max(a)]
    }

    /// Mes calendario de un día, contado desde enero de 2018.
    fn mes(&self, dia: u16) -> usize {
        let (a, m, _) = self.fechas[dia as usize];
        (a as usize - 2018) * 12 + m as usize - 1
    }

    /// Valida el rango y, si es una categoría sensible por colonia, que sean meses completos.
    fn rango(&self, desde: u16, hasta: u16, protegida: bool) -> Result<(), String> {
        if desde < self.primero || hasta as usize >= self.fechas.len() {
            return Err("fecha fuera del rango de datos".into());
        }
        if desde > hasta {
            return Err("'desde' no puede ser posterior a 'hasta'".into());
        }
        let (a, m, d) = self.fechas[hasta as usize];
        if protegida && (self.fechas[desde as usize].2 != 1 || d != dias_del_mes(a, m)) {
            return Err(
                "por privacidad, esta categoría por colonia solo se consulta por meses completos \
                 ('desde' día 1 y 'hasta' fin de mes)"
                    .into(),
            );
        }
        Ok(())
    }

    /// Total por colonia. Sin categoría excluye las sensibles.
    pub fn mapa(&self, desde: u16, hasta: u16, cat: Option<u8>) -> Result<Mapa, String> {
        let protegida = cat.is_some_and(sensible);
        self.rango(desde, hasta, protegida)?;
        let cuantas = self.catalogo.colonias.len();
        let (mut n, mut ocultos) = (vec![0u32; cuantas], vec![0u32; cuantas]);
        // Mes por mes: `n` es siempre la suma de los meses publicables, así restar rangos no revela nada
        let regs = self.entre(desde, hasta);
        for mes in regs.chunk_by(|a, b| self.mes(a.dia) == self.mes(b.dia)) {
            let mut celdas = vec![0u32; cuantas];
            for r in mes {
                if cat.map_or(!sensible(r.categoria), |c| r.categoria == c) {
                    celdas[r.colonia as usize] += 1;
                }
            }
            for (id, &celda) in celdas.iter().enumerate() {
                match publicar(celda, protegida) {
                    Some(x) => n[id] += x,
                    None => ocultos[id] += 1,
                }
            }
        }
        let sin_poligono = (self.catalogo.colonias.iter().zip(&n))
            .filter(|(c, _)| c.cvegeo.is_none())
            .map(|(_, n)| n)
            .sum();
        Ok(Mapa {
            total: n.iter().sum(),
            sin_poligono,
            excluye: excluidas(cat.is_none()),
            colonias: (n.into_iter().zip(ocultos).enumerate())
                .filter(|&(_, (n, o))| n > 0 || o > 0)
                .map(|(id, (n, meses_ocultos))| CeldaMapa {
                    id,
                    n,
                    meses_ocultos,
                })
                .collect(),
        })
    }

    /// Un valor por día o por mes calendario. Con colonia y sin categoría excluye las sensibles.
    pub fn serie(
        &self,
        colonia: Option<usize>,
        cat: Option<u8>,
        desde: u16,
        hasta: u16,
        grano: Grano,
    ) -> Result<Serie, String> {
        if colonia.is_some_and(|c| c >= self.catalogo.colonias.len()) {
            return Err("colonia desconocida".into());
        }
        let protegida = colonia.is_some() && cat.is_some_and(sensible);
        if protegida && grano == Grano::Dia {
            return Err(
                "por privacidad, esta categoría por colonia solo se consulta por mes".into(),
            );
        }
        self.rango(desde, hasta, protegida)?;
        let (base, cubeta): (usize, Box<dyn Fn(u16) -> usize + '_>) = match grano {
            Grano::Dia => (desde as usize, Box::new(|d| d as usize)),
            Grano::Mes => (self.mes(desde), Box::new(|d| self.mes(d))),
        };
        let mut valores = vec![0u32; cubeta(hasta) - base + 1];
        for r in self.entre(desde, hasta) {
            let de_colonia = colonia.is_none_or(|c| r.colonia as usize == c);
            let de_cat = match cat {
                Some(c) => r.categoria == c,
                None => colonia.is_none() || !sensible(r.categoria),
            };
            if de_colonia && de_cat {
                valores[cubeta(r.dia) - base] += 1;
            }
        }
        let (a, m, d) = self.fechas[desde as usize];
        let (grano, inicio) = match grano {
            Grano::Dia => ("dia", texto((a, m, d))),
            Grano::Mes => ("mes", texto((a, m, 1))),
        };
        Ok(Serie {
            grano,
            inicio,
            excluye: excluidas(colonia.is_some() && cat.is_none()),
            valores: valores
                .into_iter()
                .map(|v| publicar(v, protegida))
                .collect(),
        })
    }

    /// Los `cuantos` días con más llamadas de tormenta.
    pub fn tormentas(&self, cuantos: usize) -> Vec<DiaTormenta> {
        let mut dias: Vec<(u16, u32)> = (0u16..)
            .zip(self.tormenta_dia.iter().copied())
            .filter(|&(_, total)| total > 0)
            .collect();
        dias.sort_by_key(|&(dia, total)| (Reverse(total), dia));
        dias.into_iter()
            .take(cuantos)
            .map(|(dia, total)| DiaTormenta {
                fecha: self.texto_fecha(dia),
                total,
            })
            .collect()
    }

    /// Detalle de tormenta de un día, por hora, tipo y colonia.
    pub fn tormenta(&self, dia: u16) -> Result<Tormenta, String> {
        self.rango(dia, dia, false)?;
        let anio = self.fechas[dia as usize].0;
        let a = self.fechas.partition_point(|f| f.0 < anio);
        let a = a.max(self.primero as usize);
        let b = self.fechas.partition_point(|f| f.0 <= anio);

        let mut ciudad = Detalle::default();
        let cuantas = self.catalogo.colonias.len();
        let mut colonias = vec![Detalle::default(); cuantas];
        let mut del_anio = vec![0u32; cuantas];
        for r in self.entre(a as u16, (b - 1) as u16) {
            if r.categoria != CAT_TORMENTA {
                continue;
            }
            del_anio[r.colonia as usize] += 1;
            if r.dia == dia {
                // `nuevo` garantiza que toda llamada de tormenta tiene uno de los cuatro tipos
                let tipo = self.tipo_tormenta[r.tipo as usize].unwrap_or_default();
                ciudad.sumar(r, tipo);
                colonias[r.colonia as usize].sumar(r, tipo);
            }
        }
        ciudad.comparar(self.tormenta_dia[a..b].iter().sum(), b - a);
        let mut colonias: Vec<ColoniaTormenta> = (colonias.into_iter().zip(del_anio).enumerate())
            .filter(|(_, (d, _))| d.total > 0)
            .map(|(id, (mut detalle, total))| {
                detalle.comparar(total, b - a);
                ColoniaTormenta { id, detalle }
            })
            .collect();
        colonias.sort_by_key(|c| (Reverse(c.detalle.total), c.id));
        Ok(Tormenta {
            fecha: self.texto_fecha(dia),
            lluvia: self.lluvia_del_dia(dia, &ciudad),
            ciudad,
            colonias,
        })
    }

    fn lluvia_del_dia(&self, dia: u16, ciudad: &Detalle) -> LluviaDia {
        let base = dia as usize * 24;
        let pico = (0..24)
            .min_by_key(|&h| Reverse(ciudad.horas[h]))
            .unwrap_or_default();
        // Sin llamadas de tormenta no hay pico que explicar
        let inicio = (ciudad.total > 0)
            .then(|| inicio_episodio(&self.lluvia.aeropuerto, base + pico))
            .flatten();
        LluviaDia {
            mm: self.lluvia.mm[base..base + 24].to_vec(),
            aeropuerto: self.lluvia.aeropuerto[base..base + 24].to_vec(),
            inicio: inicio
                .map(|i| format!("{}T{:02}:00", self.texto_fecha((i / 24) as u16), i % 24)),
            pico,
            horas_despues: inicio.map(|i| base + pico - i),
        }
    }

    pub fn respuesta_lluvia(&self) -> &RespuestaLluvia {
        &self.respuesta_lluvia
    }

    /// Promedio de llamadas de tormenta hora por hora alrededor del inicio de cada episodio,
    /// contra lo usual a esa hora del reloj en ese mes calendario.
    fn calcular_respuesta(&self) -> RespuestaLluvia {
        let desde = self.primero as usize;
        let hasta = self.fechas.partition_point(|&f| f <= COMPARABLE_HASTA);
        if hasta <= desde {
            return RespuestaLluvia::default();
        }
        let mut por_hora = vec![0u32; hasta * 24];
        for r in self.entre(self.primero, (hasta - 1) as u16) {
            if r.categoria == CAT_TORMENTA {
                por_hora[r.dia as usize * 24 + r.hora as usize] += 1;
            }
        }
        let mes = |hora: usize| self.fechas[hora / 24].1 as usize - 1;
        let (mut suma, mut horas_de_mes) = ([[0u32; 24]; 12], [[0u32; 24]; 12]);
        for (i, &n) in por_hora.iter().enumerate().skip(desde * 24) {
            suma[mes(i)][i % 24] += n;
            horas_de_mes[mes(i)][i % 24] += 1;
        }

        let inicios = inicios_secos(&self.lluvia.aeropuerto, desde * 24, hasta * 24);
        let cuantos = inicios.len().max(1) as f64;
        let mut r = RespuestaLluvia {
            episodios: inicios.len(),
            seco_antes: SECO_ANTES,
            desde: self.texto_fecha(self.primero),
            hasta: self.texto_fecha((hasta - 1) as u16),
            ..Default::default()
        };
        for k in -(VENTANA.0 as isize)..=VENTANA.1 as isize {
            let (mut llamadas, mut usual) = (0.0, 0.0);
            for &inicio in &inicios {
                let i = inicio.wrapping_add_signed(k);
                llamadas += f64::from(por_hora[i]);
                let (m, h) = (mes(i), i % 24);
                usual += f64::from(suma[m][h]) / f64::from(horas_de_mes[m][h]);
            }
            r.horas.push(k);
            r.veces
                .push((usual > 0.0).then(|| redondear(llamadas / usual, 1)));
            r.llamadas.push(redondear(llamadas / cuantos, 2));
            r.usual.push(redondear(usual / cuantos, 2));
        }
        r
    }
}
