use std::net::SocketAddr;
use std::sync::Arc;

/// Shared test context: boots the real app against test DB + Redis.
pub struct TestContext {
    pub client: reqwest::Client,
    pub base_url: String,
}

impl TestContext {
    pub async fn new() -> Self {
        dotenvy::dotenv().ok();

        let database_url =
            std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
                std::env::var("DATABASE_URL")
                    .expect("DATABASE_URL or TEST_DATABASE_URL must be set")
            });
        let redis_url = std::env::var("REDIS_URL").unwrap_or("redis://127.0.0.1:6379".into());
        let jwt_secret = "test-secret".to_string();

        // Connect to DB and run migrations
        let db = sqlx::postgres::PgPoolOptions::new()
            .max_connections(5)
            .connect(&database_url)
            .await
            .expect("Failed to connect to test database");

        sqlx::migrate!("./migrations")
            .run(&db)
            .await
            .expect("Failed to run migrations");

        // Clean tables for test isolation
        sqlx::query("DELETE FROM uploads").execute(&db).await.ok();
        sqlx::query("DELETE FROM items").execute(&db).await.ok();
        sqlx::query("DELETE FROM users").execute(&db).await.ok();

        // Redis
        let redis_client = redis::Client::open(redis_url.as_str()).unwrap();
        let redis = redis::aio::ConnectionManager::new(redis_client)
            .await
            .expect("Failed to connect to Redis");

        // Storage (mock-like: will fail on actual upload but fine for non-upload tests)
        let config = upgrade_backend::Config {
            database_url,
            redis_url,
            jwt_secret: jwt_secret.clone(),
            host: "127.0.0.1".parse().unwrap(),
            port: 0,
            base_url: "http://localhost:0".into(),
            smtp_host: None,
            smtp_user: None,
            smtp_pass: None,
            smtp_from: None,
            s3_endpoint: Some("http://localhost:9000".into()),
            s3_region: Some("us-east-1".into()),
            s3_bucket: Some("test-uploads".into()),
            s3_access_key: Some("minioadmin".into()),
            s3_secret_key: Some("minioadmin".into()),
        };

        let email_client = Arc::new(upgrade_backend::email::EmailClient::new(&config));
        let storage_client = Arc::new(upgrade_backend::storage::StorageClient::new(&config));
        let ws_broadcast = upgrade_backend::ws::create_broadcast();

        let state = upgrade_backend::AppState {
            db,
            redis,
            jwt_secret,
            ws_broadcast,
            email_client,
            storage: storage_client,
        };

        // Build app
        let app = axum::Router::new()
            .nest("/api", upgrade_backend::routes::router())
            .layer(tower_http::cors::CorsLayer::permissive())
            .with_state(state);

        // Bind to random port
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
                .await
                .unwrap();
        });

        Self {
            client: reqwest::Client::new(),
            base_url: format!("http://{addr}"),
        }
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }
}
