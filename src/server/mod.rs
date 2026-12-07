pub mod api;
pub mod security;
pub mod ws;

use crate::config::AppConfig;
use crate::decks::DeckCatalog;
use crate::game::Lobby;
use crate::server::security::{security_headers, RateLimiter};
use axum::extract::DefaultBodyLimit;
use axum::middleware;
use axum::routing::{get, post};
use axum::Router;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, Mutex, RwLock};
use tower_http::compression::CompressionLayer;
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;

pub struct LobbyHandle {
    pub lobby: Mutex<Lobby>,
    pub tx: broadcast::Sender<()>,
}

impl LobbyHandle {
    pub fn new(lobby: Lobby) -> Self {
        let (tx, _) = broadcast::channel(64);
        Self {
            lobby: Mutex::new(lobby),
            tx,
        }
    }

    pub fn broadcast(&self) {
        let _ = self.tx.send(());
    }
}

pub struct AppState {
    pub config: AppConfig,
    pub catalog: Arc<DeckCatalog>,
    pub lobbies: RwLock<HashMap<String, Arc<LobbyHandle>>>,
    pub rate_limiter: RateLimiter,
}

impl AppState {
    pub fn new(config: AppConfig, catalog: DeckCatalog) -> Arc<Self> {
        let rate_limiter = RateLimiter::new(config.rate_limit_per_sec, config.rate_limit_burst);
        Arc::new(Self {
            config,
            catalog: Arc::new(catalog),
            lobbies: RwLock::new(HashMap::new()),
            rate_limiter,
        })
    }
}

pub fn build_router(state: Arc<AppState>) -> Router {
    let static_service = ServeDir::new(&state.config.static_dir);

    Router::new()
        .route("/api/health", get(api::health))
        .route("/api/packs", get(api::list_packs))
        .route("/api/lobbies", get(api::list_lobbies).post(api::create_lobby))
        .route("/api/lobbies/{code}/join", post(api::join_lobby))
        .route("/ws/{code}", get(ws::ws_handler))
        .fallback_service(static_service)
        .layer(DefaultBodyLimit::max(256 * 1024))
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .layer(middleware::from_fn(security_headers))
        .with_state(state)
}

pub fn spawn_background_ticker(state: Arc<AppState>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        loop {
            interval.tick().await;
            let handles: Vec<(String, Arc<LobbyHandle>)> = {
                let map = state.lobbies.read().await;
                map.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
            };

            let mut expired = Vec::new();
            let timeout_secs = state.config.idle_lobby_timeout_secs;
            let empty_timeout_secs = state.config.empty_lobby_timeout_secs;
            let grace_secs = state.config.disconnect_away_grace_secs;

            for (code, handle) in handles {
                let mut lobby = handle.lobby.lock().await;
                let all_offline_expired = lobby
                    .all_humans_offline_since
                    .is_some_and(|t| t.elapsed().as_secs() >= empty_timeout_secs);

                if lobby.human_count() == 0
                    || all_offline_expired
                    || lobby.last_activity.elapsed().as_secs() >= timeout_secs
                {
                    expired.push(code);
                    continue;
                }
                let changed_disc = lobby.tick_disconnects(grace_secs);
                let changed_timer = lobby.tick();
                if changed_disc || changed_timer {
                    handle.broadcast();
                }
            }

            if !expired.is_empty() {
                let mut map = state.lobbies.write().await;
                for code in expired {
                    map.remove(&code);
                }
            }
        }
    });
}
