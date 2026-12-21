//! ETL: data/raw/213.xlsx -> data/build/{llamadas.bin,catalogo.json} y data/ref/tipos.csv
use ctrl_h::*;
use std::{fs, io::BufWriter, path::Path, time::Instant};

fn main() -> Res<()> {
    let inicio = Instant::now();
    fs::create_dir_all("data/build")?;
    fs::create_dir_all("data/ref")?;

    let mut l = leer_excel(Path::new("data/raw/213.xlsx"))?;
    let totales = totales_por_tipo(&l.registros, l.tipos.len());
    let categorias = tipos_ref(Path::new("data/ref/tipos.csv"), &l.tipos, &totales)?;
    for r in &mut l.registros {
        r.categoria = categorias[r.tipo as usize];
    }

    escribir_bin(
        &mut BufWriter::new(fs::File::create("data/build/llamadas.bin")?),
        &l.registros,
    )?;
    let cat = Catalogo {
        colonias: l.colonias.clone(),
        tipos: l.tipos.clone(),
        categorias: CATEGORIAS.map(String::from).to_vec(),
    };
    fs::write("data/build/catalogo.json", serde_json::to_vec(&cat)?)?;

    for (anio, n) in &l.por_anio {
        println!("{anio}: {n} filas");
    }
    println!("total: {} filas, {} vacías", l.registros.len(), l.vacias);
    let (min, max) = (l.registros[0].dia, l.registros[l.registros.len() - 1].dia);
    println!("fechas: {:?} a {:?}", fecha(min), fecha(max));
    println!("colonias: {}, tipos: {}", l.colonias.len(), l.tipos.len());
    println!(
        "filas idénticas (repeticiones): {}",
        duplicados(&l.registros)
    );
    let sin = l
        .colonias
        .binary_search(&"SIN COLONIA".to_string())
        .map_or(0, |i| {
            l.registros
                .iter()
                .filter(|r| r.colonia as usize == i)
                .count()
        });
    println!("SIN COLONIA: {sin}");
    let bytes = fs::metadata("data/build/llamadas.bin")?.len();
    println!("llamadas.bin: {bytes} bytes");
    println!("tiempo: {:.1} s", inicio.elapsed().as_secs_f64());
    Ok(())
}
