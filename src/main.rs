mod history;
mod io;
mod model;
mod rules;
mod server;
mod solver;

use crate::io::StateStore;
use crate::server::{build_router, AppRuntime};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[tokio::main]
async fn main() {
    let addr = std::env::var("AQUAGRID_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".to_string());
    let data_dir = std::env::var("AQUAGRID_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("./data"));

    let store = StateStore::new(data_dir);
    let runtime = Arc::new(Mutex::new(AppRuntime::new(store)));
    let app = build_router(runtime);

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
