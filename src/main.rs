#![forbid(unsafe_code)]

use rust_massivedecks::config::AppConfig;
use rust_massivedecks::decks::loader::load_catalog_from_dir;
use rust_massivedecks::server::{build_router, spawn_background_ticker, AppState};
use std::net::SocketAddr;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    let cfg = AppConfig::from_env();

    if std::env::args().any(|a| a == "--healthcheck") {
        use std::io::{Read, Write};
        let addr = format!("127.0.0.1:{}", cfg.port);
        if let Ok(mut stream) = std::net::TcpStream::connect(&addr) {
            let req = format!("GET /api/health HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
            if stream.write_all(req.as_bytes()).is_ok() {
                let mut buf = [0u8; 64];
                if let Ok(n) = stream.read(&mut buf) {
                    let resp = String::from_utf8_lossy(&buf[..n]);
                    if resp.contains("200 OK") {
                        std::process::exit(0);
                    }
                }
            }
        }
        std::process::exit(1);
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let catalog = load_catalog_from_dir(&cfg.data_dir);
    info!(
        packs = catalog.packs.len(),
        white_cards = catalog.white.len(),
        black_cards = catalog.black.len(),
        "Card catalog initialized"
    );

    let addr = SocketAddr::new(cfg.host, cfg.port);
    let state = AppState::new(cfg, catalog);
    spawn_background_ticker(state.clone());

    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind TCP listener");

    info!(address = %addr, "rust-massivedecks listening");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .expect("Server error");
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    info!("Shutdown signal received, exiting cleanly");
}
