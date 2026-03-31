use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use axum::routing::get;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

mod auth;
mod config;
mod db;
pub mod email;
mod errors;
mod metrics;
mod openapi;
mod pagination;
mod rate_limit;
mod rbac;
mod redis_client;
pub mod routes;
pub mod storage;
pub mod ws;

pub use config::Config;

#[derive(Clone)]
pub struct AppState {
    pub db: sqlx::PgPool,
    pub redis: redis::aio::ConnectionManager,
    pub jwt_secret: String,
    pub ws_broadcast: ws::WsBroadcast,
    pub email_client: Arc<email::EmailClient>,
    pub storage: Arc<storage::StorageClient>,
}

pub fn build_app(
    state: AppState,
    metrics_handle: metrics_exporter_prometheus::PrometheusHandle,
) -> Router {
    Router::new()
        .merge(SwaggerUi::new("/swagger-ui").url(
            "/api-docs/openapi.json",
            openapi::ApiDoc::openapi(),
        ))
        .nest("/api", routes::router())
        .route("/api/ws", get(ws::ws_handler))
        .route(
            "/metrics",
            get(move || {
                let handle = metrics_handle.clone();
                async move { handle.render() }
            }),
        )
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            rate_limit::rate_limit,
        ))
        .layer(axum::middleware::from_fn(metrics::track_metrics))
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

pub async fn run() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    init_tracing();

    let config = Config::from_env();

    let db = db::connect(&config.database_url).await?;
    sqlx::migrate!("./migrations").run(&db).await?;

    let redis = redis_client::connect(&config.redis_url).await?;
    let email_client = Arc::new(email::EmailClient::new(&config));
    let storage_client = Arc::new(storage::StorageClient::new(&config));
    let ws_broadcast = ws::create_broadcast();
    let metrics_handle = metrics::install();

    let state = AppState {
        db,
        redis,
        jwt_secret: config.jwt_secret,
        ws_broadcast,
        email_client,
        storage: storage_client,
    };

    let addr = SocketAddr::from((config.host, config.port));
    let app = build_app(state, metrics_handle);

    tracing::info!("Backend listening on {addr}");
    tracing::info!("Swagger UI at http://{addr}/swagger-ui/");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;

    Ok(())
}

fn init_tracing() {
    let is_prod = std::env::var("RUST_LOG")
        .map(|value| !value.contains("debug") && !value.contains("trace"))
        .unwrap_or(true);

    if is_prod {
        tracing_subscriber::fmt()
            .json()
            .with_env_filter(EnvFilter::from_default_env())
            .init();
    } else {
        tracing_subscriber::fmt()
            .with_env_filter(EnvFilter::from_default_env())
            .init();
    }
}
