use crate::decks::PackMeta;
use crate::error::AppError;
use crate::game::engine::{generate_lobby_code, UserRole};
use crate::game::{Lobby, LobbySummary};
use crate::server::security::{extract_client_ip, validate_origin, OptionalConnectInfo};
use crate::server::{AppState, LobbyHandle};
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::Json;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub packs: usize,
    pub lobbies: usize,
}

pub async fn health(State(state): State<Arc<AppState>>) -> Json<HealthResponse> {
    let lobbies = state.lobbies.read().await.len();
    Json(HealthResponse {
        status: "ok",
        packs: state.catalog.packs.len(),
        lobbies,
    })
}

#[derive(Deserialize)]
pub struct PackQuery {
    #[serde(default)]
    pub q: Option<String>,
    #[serde(default)]
    pub official: Option<bool>,
}

pub async fn list_packs(
    State(state): State<Arc<AppState>>,
    Query(query): Query<PackQuery>,
) -> Json<Vec<PackMeta>> {
    let packs: Vec<PackMeta> = state
        .catalog
        .search_packs(query.q.as_deref(), query.official)
        .into_iter()
        .cloned()
        .collect();
    Json(packs)
}

pub async fn list_lobbies(State(state): State<Arc<AppState>>) -> Json<Vec<LobbySummary>> {
    let handles: Vec<Arc<LobbyHandle>> = {
        let map = state.lobbies.read().await;
        map.values().cloned().collect()
    };

    let mut summaries = Vec::new();
    for h in handles {
        let lobby = h.lobby.lock().await;
        if lobby.is_public {
            summaries.push(lobby.summary());
        }
    }
    Json(summaries)
}

#[derive(Deserialize)]
pub struct CreateLobbyRequest {
    pub lobby_name: String,
    pub player_name: String,
    #[serde(default = "default_true")]
    pub is_public: bool,
    #[serde(default)]
    pub password: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Serialize)]
pub struct AuthLobbyResponse {
    pub code: String,
    pub user_id: String,
    pub token: String,
}

pub async fn create_lobby(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    OptionalConnectInfo(connect_info): OptionalConnectInfo,
    Json(req): Json<CreateLobbyRequest>,
) -> Result<Json<AuthLobbyResponse>, AppError> {
    validate_origin(&headers, &state.config.allowed_origins)
        .map_err(|_| AppError::Forbidden("Origin not allowed".to_string()))?;
    let ip = extract_client_ip(
        &headers,
        connect_info,
        state.config.trust_proxy_headers,
    );
    state.rate_limiter.check(ip)?;

    let mut lobbies = state.lobbies.write().await;
    if lobbies.len() >= state.config.max_lobbies {
        return Err(AppError::ServiceUnavailable(
            "Server lobby capacity reached, please try again later".to_string(),
        ));
    }

    let mut code = generate_lobby_code();
    while lobbies.contains_key(&code) {
        code = generate_lobby_code();
    }

    let (lobby, user_id, token) = Lobby::new(
        code.clone(),
        req.lobby_name,
        req.player_name,
        req.is_public,
        req.password,
        &state.catalog,
    );

    let handle = Arc::new(LobbyHandle::new(lobby));
    lobbies.insert(code.clone(), handle);

    Ok(Json(AuthLobbyResponse {
        code,
        user_id,
        token,
    }))
}

#[derive(Deserialize)]
pub struct JoinLobbyRequest {
    pub player_name: String,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default = "default_role")]
    pub role: UserRole,
}

fn default_role() -> UserRole {
    UserRole::Player
}

pub async fn join_lobby(
    State(state): State<Arc<AppState>>,
    Path(code): Path<String>,
    headers: HeaderMap,
    OptionalConnectInfo(connect_info): OptionalConnectInfo,
    Json(req): Json<JoinLobbyRequest>,
) -> Result<Json<AuthLobbyResponse>, AppError> {
    validate_origin(&headers, &state.config.allowed_origins)
        .map_err(|_| AppError::Forbidden("Origin not allowed".to_string()))?;
    let ip = extract_client_ip(
        &headers,
        connect_info,
        state.config.trust_proxy_headers,
    );
    state.rate_limiter.check(ip)?;

    let clean_code = code.trim().to_uppercase();
    let handle = {
        let map = state.lobbies.read().await;
        map.get(&clean_code)
            .cloned()
            .ok_or_else(|| AppError::NotFound("Lobby not found".to_string()))?
    };

    let (user_id, token) = {
        let mut lobby = handle.lobby.lock().await;
        lobby.join_user(
            &req.player_name,
            req.password.as_deref(),
            req.role,
            state.config.max_players_per_lobby,
        )?
    };
    handle.broadcast();

    Ok(Json(AuthLobbyResponse {
        code: clean_code,
        user_id,
        token,
    }))
}
