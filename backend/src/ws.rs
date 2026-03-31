use axum::extract::ws::{Message, WebSocket};
use axum::extract::{State, WebSocketUpgrade};
use axum::response::Response;
use futures::{SinkExt, StreamExt};
use std::sync::Arc;
use tokio::sync::broadcast;

use crate::AppState;
use crate::auth;

/// Event broadcast to all connected WebSocket clients.
#[derive(Clone, Debug, serde::Serialize)]
pub struct WsEvent {
    pub event: String,
    pub payload: serde_json::Value,
}

pub type WsBroadcast = Arc<broadcast::Sender<WsEvent>>;

pub fn create_broadcast() -> WsBroadcast {
    let (tx, _) = broadcast::channel(256);
    Arc::new(tx)
}

/// WebSocket upgrade handler. Authenticates via `token` query param.
pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    axum::extract::Query(params): axum::extract::Query<WsQueryParams>,
) -> Response {
    // Validate JWT from query param
    match auth::validate_token(&params.token, &state.jwt_secret) {
        Ok(claims) => ws.on_upgrade(move |socket| handle_socket(socket, state, claims.sub)),
        Err(_) => Response::builder()
            .status(401)
            .body("Unauthorized".into())
            .unwrap(),
    }
}

#[derive(serde::Deserialize)]
pub struct WsQueryParams {
    pub token: String,
}

async fn handle_socket(socket: WebSocket, state: AppState, user_id: uuid::Uuid) {
    let (mut sink, mut stream) = socket.split();
    let mut rx = state.ws_broadcast.subscribe();

    tracing::info!(%user_id, "WebSocket connected");

    // Forward broadcast events to this client
    let send_task = tokio::spawn(async move {
        while let Ok(event) = rx.recv().await {
            let msg = serde_json::to_string(&event).unwrap_or_default();
            if sink.send(Message::Text(msg.into())).await.is_err() {
                break;
            }
        }
    });

    // Read messages (keep-alive pongs handled automatically; discard client messages)
    let recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = stream.next().await {
            if matches!(msg, Message::Close(_)) {
                break;
            }
        }
    });

    tokio::select! {
        _ = send_task => {},
        _ = recv_task => {},
    }

    tracing::info!(%user_id, "WebSocket disconnected");
}

/// Helper to broadcast an event from route handlers.
pub fn broadcast_event(tx: &WsBroadcast, event: &str, payload: serde_json::Value) {
    let _ = tx.send(WsEvent {
        event: event.to_string(),
        payload,
    });
}
