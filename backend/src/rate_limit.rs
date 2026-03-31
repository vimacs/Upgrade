use axum::extract::{ConnectInfo, Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::net::SocketAddr;

use crate::AppState;

const WINDOW_SECS: u64 = 60;
const MAX_REQUESTS: i64 = 100;

/// Rate limiting middleware using Redis sliding window counter.
/// Allows MAX_REQUESTS per WINDOW_SECS per IP address.
pub async fn rate_limit(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    request: Request,
    next: Next,
) -> Response {
    let key = format!("rate_limit:{}", addr.ip());

    let mut conn = state.redis.clone();

    let count: i64 = match redis::pipe()
        .atomic()
        .incr(&key, 1i64)
        .expire(&key, WINDOW_SECS as i64)
        .ignore()
        .query_async(&mut conn)
        .await
    {
        Ok(result) => {
            let counts: Vec<i64> = result;
            counts.first().copied().unwrap_or(1)
        }
        Err(err) => {
            tracing::warn!("Rate limit Redis error: {err}, allowing request");
            return next.run(request).await;
        }
    };

    if count > MAX_REQUESTS {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            [("Retry-After", WINDOW_SECS.to_string())],
            "Too many requests",
        )
            .into_response();
    }

    let mut response = next.run(request).await;

    response.headers_mut().insert(
        "X-RateLimit-Limit",
        MAX_REQUESTS.to_string().parse().unwrap(),
    );
    response.headers_mut().insert(
        "X-RateLimit-Remaining",
        (MAX_REQUESTS - count).max(0).to_string().parse().unwrap(),
    );

    response
}
