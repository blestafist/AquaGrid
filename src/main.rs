mod generator;
mod history;
mod io;
mod model;
mod rules;
mod server;
mod solver;

use crate::io::PresetStore;
use crate::server::build_router;
use std::path::PathBuf;

#[tokio::main]
async fn main() {
    let addr = std::env::var("AQUAGRID_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".to_string());
    let data_dir = std::env::var("AQUAGRID_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("./data"));

    let app = build_router(PresetStore::new(data_dir)).expect("failed to load shared presets");

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("failed to bind TCP listener");
    println!("AquaGrid server listening on http://{addr}");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("server exited with error");
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}
