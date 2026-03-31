use axum::Router;

use crate::AppState;

pub mod admin;
pub mod auth;
pub mod health;
pub mod items;
pub mod uploads;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(health::router())
        .merge(auth::router())
        .merge(items::router())
        .merge(uploads::router())
        .merge(admin::router())
}
