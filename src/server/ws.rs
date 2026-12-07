use crate::game::engine::PublicLobbyState;
use crate::game::ClientAction;
use crate::server::security::{extract_client_ip, validate_origin, OptionalConnectInfo};
use crate::server::{AppState, LobbyHandle};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::timeout;

const MAX_WS_FRAME_BYTES: usize = 32 * 1024;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum WsIncoming {
    Auth { token: String },
    Action(ClientAction),
    Ping,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum WsOutgoing {
    State { state: Box<PublicLobbyState> },
    Error { message: String },
    Pong,
}

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
    Path(code): Path<String>,
    headers: HeaderMap,
    OptionalConnectInfo(connect_info): OptionalConnectInfo,
) -> Result<Response, StatusCode> {
    validate_origin(&headers, &state.config.allowed_origins)?;

    let ip = extract_client_ip(
        &headers,
        connect_info,
        state.config.trust_proxy_headers,
    );
    if state.rate_limiter.check(ip).is_err() {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    let clean_code = code.trim().to_uppercase();
    let handle = {
        let map = state.lobbies.read().await;
        map.get(&clean_code).cloned()
    };

    let Some(handle) = handle else {
        return Err(StatusCode::NOT_FOUND);
    };

    Ok(ws
        .max_message_size(MAX_WS_FRAME_BYTES)
        .max_frame_size(MAX_WS_FRAME_BYTES)
        .on_upgrade(move |socket| handle_socket(socket, state, handle, ip)))
}

async fn handle_socket(
    mut socket: WebSocket,
    state: Arc<AppState>,
    handle: Arc<LobbyHandle>,
    ip: std::net::IpAddr,
) {
    let auth_res = timeout(Duration::from_secs(10), async {
        while let Some(Ok(msg)) = socket.recv().await {
            if let Message::Text(txt) = msg {
                if txt.len() > MAX_WS_FRAME_BYTES {
                    return None;
                }
                if let Ok(WsIncoming::Auth { token }) = serde_json::from_str::<WsIncoming>(&txt) {
                    return Some(token);
                }
            }
        }
        None
    })
    .await;

    let Some(Some(token)) = auth_res.ok() else {
        let _ = send_json(
            &mut socket,
            &WsOutgoing::Error {
                message: "Authentication timeout or invalid auth frame".to_string(),
            },
        )
        .await;
        return;
    };

    let user_id = {
        let mut lobby = handle.lobby.lock().await;
        let found = lobby.find_user_by_token(&token).map(|u| u.id.clone());
        if let Some(ref uid) = found {
            lobby.mark_user_connected(uid);
        }
        found
    };

    let Some(user_id) = user_id else {
        let _ = send_json(
            &mut socket,
            &WsOutgoing::Error {
                message: "Invalid or expired session token".to_string(),
            },
        )
        .await;
        return;
    };

    handle.broadcast();
    let mut rx = handle.tx.subscribe();

    if send_current_state(&mut socket, &handle, &user_id).await.is_err() {
        mark_disconnected(&handle, &user_id).await;
        return;
    }

    loop {
        tokio::select! {
            recv = socket.recv() => {
                match recv {
                    Some(Ok(Message::Text(txt))) => {
                        if txt.len() > MAX_WS_FRAME_BYTES {
                            let _ = send_json(&mut socket, &WsOutgoing::Error {
                                message: "Message too large".to_string(),
                            }).await;
                            continue;
                        }
                        if state.rate_limiter.check(ip).is_err() {
                            let _ = send_json(&mut socket, &WsOutgoing::Error {
                                message: "Rate limit exceeded".to_string(),
                            }).await;
                            continue;
                        }
                        match serde_json::from_str::<WsIncoming>(&txt) {
                            Ok(WsIncoming::Ping) => {
                                if send_json(&mut socket, &WsOutgoing::Pong).await.is_err() {
                                    break;
                                }
                            }
                            Ok(WsIncoming::Action(action)) => {
                                let is_leave = matches!(action, ClientAction::Leave);
                                let (res, code_if_empty) = {
                                    let mut lobby = handle.lobby.lock().await;
                                    let res = lobby.handle_action(
                                        &user_id,
                                        action,
                                        &state.catalog,
                                        state.config.max_players_per_lobby,
                                        state.config.max_custom_cards,
                                    );
                                    let empty_code = if res.is_ok() && lobby.human_count() == 0 {
                                        Some(lobby.code.clone())
                                    } else {
                                        None
                                    };
                                    (res, empty_code)
                                };
                                match res {
                                    Ok(()) => {
                                        if let Some(code) = code_if_empty {
                                            state.lobbies.write().await.remove(&code);
                                            break;
                                        }
                                        handle.broadcast();
                                        if is_leave {
                                            break;
                                        }
                                    }
                                    Err(err) => {
                                        if send_json(&mut socket, &WsOutgoing::Error {
                                            message: err.to_string(),
                                        }).await.is_err() {
                                            break;
                                        }
                                    }
                                }
                            }
                            Ok(WsIncoming::Auth { .. }) => {}
                            Err(e) => {
                                let _ = send_json(&mut socket, &WsOutgoing::Error {
                                    message: format!("Invalid action payload: {e}"),
                                }).await;
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {}
                    Some(Err(_)) => break,
                }
            }
            changed = rx.recv() => {
                match changed {
                    Ok(()) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                        if send_current_state(&mut socket, &handle, &user_id).await.is_err() {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    }

    mark_disconnected(&handle, &user_id).await;
}

async fn send_current_state(
    socket: &mut WebSocket,
    handle: &LobbyHandle,
    user_id: &str,
) -> Result<(), ()> {
    let public_state = {
        let lobby = handle.lobby.lock().await;
        if !lobby.users.iter().any(|u| u.id == user_id) {
            return Err(());
        }
        lobby.public_state_for(user_id)
    };
    send_json(
        socket,
        &WsOutgoing::State {
            state: Box::new(public_state),
        },
    )
    .await
}

async fn send_json(socket: &mut WebSocket, payload: &WsOutgoing) -> Result<(), ()> {
    let text = serde_json::to_string(payload).map_err(|_| ())?;
    socket.send(Message::Text(text.into())).await.map_err(|_| ())
}

async fn mark_disconnected(handle: &LobbyHandle, user_id: &str) {
    let mut lobby = handle.lobby.lock().await;
    lobby.mark_user_disconnected(user_id);
    handle.broadcast();
}
