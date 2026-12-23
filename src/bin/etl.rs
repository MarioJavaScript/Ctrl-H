//! ETL: data/raw/213.xlsx + data/build/colonias.geojson -> data/build/{llamadas.bin,catalogo.json},
//! data/ref/tipos.csv y data/ref/colonias.csv;
//! data/raw/{lluvia.json,aeropuerto.csv} -> data/build/lluvia.json (ver src/lluvia.rs)
//!
//! colonias.geojson se genera una vez, desde la raíz del repo, con (una línea por parte):
//!   npx mapshaper@0.8.25 data/raw/dcah/26_sonora/conjunto_de_datos/26as.shp encoding=latin1
//!     -filter 'cve_ent=="26" && cve_mun=="030"' -sort this.area descending
//!     -simplify interval=5 keep-shapes -clean -proj wgs84 -rename-fields nombre=nom_asen
//!     -filter-fields cvegeo,nombre,tipo -o data/build/colonias.geojson precision=0.00001
use ctrl_h::*;
use std::{fs, io::BufWriter, path::Path, time::Instant};

fn main() -> Res<()> {
    let inicio = Instant::now();
    fs::create_dir_all("data/build")?;
    fs::create_dir_all("data/ref")?;

    // Antes del Excel: si falta un archivo, se sabe de inmediato
    let mut lluvia = leer_lluvia(
        Path::new("data/raw/lluvia.json"),
        Path::new("data/raw/aeropuerto.csv"),
    )?;

    let mut l = leer_excel(Path::new("data/raw/213.xlsx"))?;
    let totales = totales_por(&l.registros, l.tipos.len(), |r| r.tipo as usize);
    let categorias = tipos_ref(Path::new("data/ref/tipos.csv"), &l.tipos, &totales)?;
    for r in &mut l.registros {
        r.categoria = categorias[r.tipo as usize];
    }
    let repetidas = duplicados(&l.registros); // antes de unir colonias

    let asentamientos = leer_asentamientos(Path::new("data/build/colonias.geojson"))?;
    let por_colonia = totales_por(&l.registros, l.colonias.len(), |r| r.colonia as usize);
    let filas = colonias_ref(
        Path::new("data/ref/colonias.csv"),
        &l.colonias,
        &por_colonia,
        &asentamientos,
    )?;
    let colonias = unir(&mut l.registros, &l.colonias, &filas, &asentamientos);

    escribir_bin(
        &mut BufWriter::new(fs::File::create("data/build/llamadas.bin")?),
        &l.registros,
    )?;
    let cat = Catalogo {
        colonias,
        tipos: l.tipos.clone(),
        categorias: CATEGORIAS.map(String::from).to_vec(),
    };
    fs::write("data/build/catalogo.json", serde_json::to_vec(&cat)?)?;

    let ultimo = l.registros.last().ok_or("el Excel no tiene llamadas")?.dia;
    lluvia.recortar((ultimo as usize + 1) * 24)?;
    fs::write("data/build/lluvia.json", serde_json::to_vec(&lluvia)?)?;

    for (anio, n) in &l.por_anio {
        println!("{anio}: {n} filas");
    }
    println!("total: {} filas, {} vacías", l.registros.len(), l.vacias);
    let (min, max) = (l.registros[0].dia, l.registros[l.registros.len() - 1].dia);
    println!("fechas: {:?} a {:?}", fecha(min), fecha(max));
    println!(
        "colonias del 911: {}, tras unir: {}, tipos: {}",
        l.colonias.len(),
        cat.colonias.len(),
        l.tipos.len()
    );
    println!("filas idénticas (repeticiones): {repetidas}");

    // Por colonia del 911 (sin SIN COLONIA): total, fila y nombre
    let mut con_colonia = Vec::new();
    for ((nombre, &total), fila) in l.colonias.iter().zip(&por_colonia).zip(&filas) {
        if nombre == SIN_COLONIA {
            println!("SIN COLONIA: {total}");
        } else {
            con_colonia.push((total, nombre, fila));
        }
    }
    let suma = |ok: fn(&FilaColonia) -> bool| -> u32 {
        con_colonia.iter().filter(|c| ok(c.2)).map(|c| c.0).sum()
    };
    let total: u32 = con_colonia.iter().map(|c| c.0).sum();
    let pct = |n: u32| 100.0 * n as f64 / total as f64;
    println!("llamadas con colonia: {total}");
    println!("en polígono: {:.1}%", pct(suma(FilaColonia::une)));
    println!(
        "en polígono si se aprobaran todas las propuestas: {:.1}%",
        pct(suma(|f| !f.cvegeo.is_empty()))
    );
    con_colonia.retain(|c| !c.2.resuelta());
    con_colonia.sort_by_key(|c| std::cmp::Reverse(c.0));
    println!(
        "sin resolver ({}), los 236 con más llamadas:",
        con_colonia.len()
    );
    for (total, nombre, f) in con_colonia.iter().take(236) {
        match f.cvegeo.is_empty() {
            true => println!("{total} {nombre} -> sin propuesta"),
            false => println!("{total} {nombre} -> {} ({})", f.nombre_inegi, f.cvegeo),
        }
    }
    let bytes = fs::metadata("data/build/llamadas.bin")?.len();
    println!("llamadas.bin: {bytes} bytes");
    println!("tiempo: {:.1} s", inicio.elapsed().as_secs_f64());
    Ok(())
}
