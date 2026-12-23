//! Servidor de Ctrl-H. Se corre desde la raíz del repo; puerto en $PORT (3000 por omisión).
use ctrl_h::*;
use std::{path::Path, sync::Arc, time::Instant};

#[tokio::main]
async fn main() {
    if let Err(e) = servir().await {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

async fn servir() -> Res<()> {
    let inicio = Instant::now();
    let puerto: u16 = match std::env::var("PORT") {
        Ok(p) => p.parse().map_err(|_| format!("PORT inválido: '{p}'"))?,
        Err(_) => 3000,
    };
    let build = Path::new("data/build");
    let datos = Arc::new(Datos::cargar(build)?);
    let app = rutas(datos.clone(), Path::new("web/dist"), build);
    let escucha = tokio::net::TcpListener::bind(("0.0.0.0", puerto)).await?;
    println!(
        "Ctrl-H en http://localhost:{puerto} ({} llamadas, cargadas en {:.2} s)",
        datos.total(),
        inicio.elapsed().as_secs_f64()
    );
    Ok(axum::serve(escucha, app).await?)
}
