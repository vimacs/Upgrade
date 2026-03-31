use axum::extract::{Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{Duration, Utc};
use rand::Rng;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::AppState;
use crate::auth::{self, AuthUser};
use crate::errors::AppError;

// ── DTOs ────────────────────────────────────────────────────────────

#[derive(Deserialize, ToSchema)]
pub struct RegisterRequest {
    pub email: String,
    pub password: String,
    pub name: String,
}

#[derive(Deserialize, ToSchema)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Serialize, ToSchema)]
pub struct AuthResponse {
    pub token: String,
    pub user: UserDto,
}

#[derive(Serialize, ToSchema)]
pub struct UserDto {
    pub id: Uuid,
    pub email: String,
    pub name: String,
    pub email_verified: bool,
}

#[derive(Deserialize)]
pub struct VerifyQuery {
    pub token: String,
}

// ── Handlers ────────────────────────────────────────────────────────

#[utoipa::path(
    post,
    path = "/api/auth/register",
    request_body = RegisterRequest,
    responses(
        (status = 200, description = "Account created", body = AuthResponse),
        (status = 400, description = "Validation error"),
        (status = 409, description = "Email already taken"),
    )
)]
pub async fn register(
    State(state): State<AppState>,
    Json(body): Json<RegisterRequest>,
) -> Result<Json<AuthResponse>, AppError> {
    if body.email.is_empty() || body.password.len() < 8 {
        return Err(AppError::BadRequest(
            "Email required and password must be at least 8 characters".into(),
        ));
    }

    let hash = auth::hash_password(&body.password)?;
    let verify_token = generate_verify_token();
    let expires = Utc::now() + Duration::hours(24);

    let user = sqlx::query_as!(
        UserRow,
        r#"INSERT INTO users (email, password, name, verify_token, verify_token_expires_at)
           VALUES ($1, $2, $3, $4, $5)
           RETURNING id, email, name, email_verified"#,
        body.email,
        hash,
        body.name,
        verify_token,
        expires,
    )
    .fetch_one(&state.db)
    .await?;

    // Send verification email (non-blocking, log errors)
    let email_client = state.email_client.clone();
    let email = user.email.clone();
    let token = verify_token.clone();
    tokio::spawn(async move {
        if let Err(e) = email_client.send_verification_email(&email, &token).await {
            tracing::error!(%email, "Failed to send verification email: {e}");
        }
    });

    let jwt = auth::create_token(user.id, &state.jwt_secret)?;

    Ok(Json(AuthResponse {
        token: jwt,
        user: UserDto {
            id: user.id,
            email: user.email,
            name: user.name,
            email_verified: user.email_verified,
        },
    }))
}

#[utoipa::path(
    post,
    path = "/api/auth/login",
    request_body = LoginRequest,
    responses(
        (status = 200, description = "Login successful", body = AuthResponse),
        (status = 401, description = "Invalid credentials"),
    )
)]
pub async fn login(
    State(state): State<AppState>,
    Json(body): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, AppError> {
    let user = sqlx::query!(
        r#"SELECT id, email, name, password, email_verified FROM users WHERE email = $1"#,
        body.email,
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::Unauthorized)?;

    if !auth::verify_password(&body.password, &user.password)? {
        return Err(AppError::Unauthorized);
    }

    let token = auth::create_token(user.id, &state.jwt_secret)?;

    Ok(Json(AuthResponse {
        token,
        user: UserDto {
            id: user.id,
            email: user.email,
            name: user.name,
            email_verified: user.email_verified,
        },
    }))
}

#[utoipa::path(
    get,
    path = "/api/auth/me",
    responses(
        (status = 200, description = "Current user", body = UserDto),
        (status = 401, description = "Not authenticated"),
    ),
    security(("bearer" = []))
)]
pub async fn me(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
) -> Result<Json<UserDto>, AppError> {
    let user = sqlx::query_as!(
        UserRow,
        r#"SELECT id, email, name, email_verified FROM users WHERE id = $1"#,
        user_id,
    )
    .fetch_one(&state.db)
    .await?;

    Ok(Json(UserDto {
        id: user.id,
        email: user.email,
        name: user.name,
        email_verified: user.email_verified,
    }))
}

#[utoipa::path(
    get,
    path = "/api/auth/verify",
    params(("token" = String, Query, description = "Email verification token")),
    responses(
        (status = 200, description = "Email verified"),
        (status = 400, description = "Invalid or expired token"),
    )
)]
pub async fn verify_email(
    State(state): State<AppState>,
    Query(params): Query<VerifyQuery>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = sqlx::query!(
        r#"UPDATE users
           SET email_verified = TRUE, verify_token = NULL, verify_token_expires_at = NULL
           WHERE verify_token = $1 AND verify_token_expires_at > now()
           RETURNING id"#,
        params.token,
    )
    .fetch_optional(&state.db)
    .await?;

    match result {
        Some(_) => Ok(Json(serde_json::json!({ "verified": true }))),
        None => Err(AppError::BadRequest("Invalid or expired token".into())),
    }
}

// ── Helpers ─────────────────────────────────────────────────────────

struct UserRow {
    id: Uuid,
    email: String,
    name: String,
    email_verified: bool,
}

fn generate_verify_token() -> String {
    let mut rng = rand::rng();
    (0..32)
        .map(|_| {
            let idx = rng.random_range(0..36);
            if idx < 10 {
                (b'0' + idx) as char
            } else {
                (b'a' + idx - 10) as char
            }
        })
        .collect()
}

// ── Router ──────────────────────────────────────────────────────────

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/register", post(register))
        .route("/auth/login", post(login))
        .route("/auth/me", get(me))
        .route("/auth/verify", get(verify_email))
}
