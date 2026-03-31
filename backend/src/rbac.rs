use axum::extract::{FromRequestParts, State};
use axum::http::request::Parts;
use uuid::Uuid;

use crate::auth;
use crate::errors::AppError;
use crate::AppState;

/// User roles matching the DB enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Admin,
}

impl Role {
    pub fn from_str(s: &str) -> Self {
        match s {
            "admin" => Role::Admin,
            _ => Role::User,
        }
    }
}

/// Extractor: authenticated user with role information.
#[derive(Debug, Clone)]
pub struct AuthUserWithRole {
    pub id: Uuid,
    pub role: Role,
}

impl FromRequestParts<AppState> for AuthUserWithRole {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get("Authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or(AppError::Unauthorized)?;

        let claims = auth::validate_token(token, &state.jwt_secret)?;

        let row = sqlx::query!(
            r#"SELECT role::text as "role!" FROM users WHERE id = $1"#,
            claims.sub,
        )
        .fetch_one(&state.db)
        .await
        .map_err(|_| AppError::Unauthorized)?;

        Ok(AuthUserWithRole {
            id: claims.sub,
            role: Role::from_str(&row.role),
        })
    }
}

/// Extractor: requires admin role. Rejects with 403 if not admin.
pub struct RequireAdmin(pub AuthUserWithRole);

impl FromRequestParts<AppState> for RequireAdmin {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = AuthUserWithRole::from_request_parts(parts, state).await?;
        if user.role != Role::Admin {
            return Err(AppError::Forbidden);
        }
        Ok(RequireAdmin(user))
    }
}
