//! Números de control del PLAN.md contra el Excel real, leído una sola vez por el mismo camino que el ETL.
use ctrl_h::*;
use std::path::Path;
use std::sync::LazyLock;

static L: LazyLock<Lectura> = LazyLock::new(|| {
    let ruta = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/raw/213.xlsx");
    leer_excel(&ruta).expect("no se pudo leer data/raw/213.xlsx")
});

/// Llamadas de una colonia en un año.
fn colonia_anio(nombre: &str, anio: u16) -> usize {
    let i = L
        .colonias
        .binary_search(&nombre.to_string())
        .expect("colonia inexistente");
    L.registros
        .iter()
        .filter(|r| r.colonia as usize == i && fecha(r.dia).0 == anio)
        .count()
}

fn es_tormenta(r: &Registro) -> bool {
    TORMENTA.contains(&L.tipos[r.tipo as usize].as_str())
}

#[test]
fn totales() {
    assert_eq!(L.registros.len(), 2_297_074);
    assert_eq!(L.vacias, 7);
    let por_anio = [
        349_131, 321_326, 298_725, 280_185, 310_077, 278_226, 269_571, 189_833,
    ];
    let esperado: Vec<_> = ANIOS.iter().copied().zip(por_anio).collect();
    assert_eq!(L.por_anio, esperado);
}

#[test]
fn fechas_y_catalogos() {
    assert_eq!(fecha(L.registros[0].dia), (2018, 1, 1));
    assert_eq!(fecha(L.registros.last().unwrap().dia), (2025, 9, 30));
    assert_eq!(L.colonias.len(), 2224);
    assert_eq!(L.tipos.len(), 474);
    assert!(L.colonias.is_sorted() && L.tipos.is_sorted());
}

#[test]
fn orden_por_dia_y_hora() {
    assert!(L.registros.is_sorted_by_key(|r| (r.dia, r.hora)));
}

#[test]
fn tormenta_2022_07_16() {
    assert_eq!(
        L.registros
            .iter()
            .filter(|r| fecha(r.dia) == (2022, 7, 16) && es_tormenta(r))
            .count(),
        136
    );
}

#[test]
fn trampas_de_colonias() {
    let sin = L
        .colonias
        .binary_search(&"SIN COLONIA".to_string())
        .unwrap();
    assert_eq!(
        L.registros
            .iter()
            .filter(|r| r.colonia as usize == sin)
            .count(),
        36_401
    );
    assert_eq!(colonia_anio("CENTRO", 2022), 12_241);
    assert_eq!(colonia_anio("CENTRO", 2024), 700);
    assert_eq!(colonia_anio("HERMOSILLO CENTRO", 2022), 1);
    assert_eq!(colonia_anio("HERMOSILLO CENTRO", 2024), 9_809);
}

#[test]
fn tormenta_son_exactamente_cuatro_tipos() {
    let mut propuestos: Vec<&str> = L
        .tipos
        .iter()
        .map(String::as_str)
        .filter(|t| proponer(t) == 0)
        .collect();
    let mut esperados = TORMENTA.to_vec();
    propuestos.sort_unstable();
    esperados.sort_unstable();
    assert_eq!(propuestos, esperados);
}

#[test]
fn unir_colonias_con_poligonos() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
    let asentamientos = leer_asentamientos(&raiz.join("data/build/colonias.geojson")).unwrap();
    let por_colonia = totales_por(&L.registros, L.colonias.len(), |r| r.colonia as usize);
    let filas = colonias_ref(
        &raiz.join("data/ref/colonias.csv"),
        &L.colonias,
        &por_colonia,
        &asentamientos,
    )
    .unwrap();
    let mut registros = L.registros.clone();
    let colonias = unir(&mut registros, &L.colonias, &filas, &asentamientos);

    assert_eq!(registros.len(), 2_297_074);
    let tormenta = registros
        .iter()
        .filter(|r| fecha(r.dia) == (2022, 7, 16) && es_tormenta(r))
        .count();
    assert_eq!(tormenta, 136);
    let sin = colonias
        .iter()
        .position(|c| c.nombre == SIN_COLONIA)
        .unwrap();
    assert_eq!(colonias[sin].cvegeo, None);
    assert_eq!(
        registros
            .iter()
            .filter(|r| r.colonia as usize == sin)
            .count(),
        36_401
    );
    let claves: Vec<_> = colonias.iter().filter_map(|c| c.cvegeo.as_ref()).collect();
    let unicas: std::collections::HashSet<_> = claves.iter().collect();
    assert_eq!(claves.len(), unicas.len());
}
