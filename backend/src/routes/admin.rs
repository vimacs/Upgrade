use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::AppState;
use crate::errors::AppError;
use crate::pagination::{PaginatedResponse, PaginationParams};
use crate::rbac::RequireAdmin;

#[derive(Serialize, ToSchema)]
pub struct AdminUserDto {
    pub id: Uuid,
    pub email: String,
    pub name: String,
    pub role: String,
    pub email_verified: bool,
}

#[derive(Deserialize)]
pub struct UpdateRole {
    pub role: String,
}

#[utoipa::path(
    get,
    path = "/api/admin/users",
    responses(
        (status = 200, description = "All users (admin only)"),
        (status = 403, description = "Forbidden"),
    ),
    security(("bearer" = []))
)]
pub async fn list_users(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
    Query(params): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<AdminUserDto>>, AppError> {
    let total = sqlx::query_scalar!(r#"SELECT COUNT(*) as "count!" FROM users"#)
        .fetch_one(&state.db)
        .await?;

    let users = sqlx::query_as!(
        AdminUserDto,
        r#"SELECT id, email, name, role::text as "role!", email_verified
           FROM users ORDER BY created_at DESC
           LIMIT $1 OFFSET $2"#,
        params.per_page(),
        params.offset(),
    )
    .fetch_all(&state.db)
    .await?;

    Ok(Json(PaginatedResponse::new(users, total, &params)))
}

#[utoipa::path(
    put,
    path = "/api/admin/users/{id}/role",
    params(("id" = Uuid, Path, description = "User ID")),
    request_body = UpdateRole,
    responses(
        (status = 200, description = "Role updated"),
        (status = 403, description = "Forbidden"),
        (status = 404, description = "User not found"),
    ),
    security(("bearer" = []))
)]
pub async fn update_user_role(
    State(state): State<AppState>,
    RequireAdmin(_admin): RequireAdmin,
    Path(user_id): Path<Uuid>,
    Json(body): Json<UpdateRole>,
) -> Result<Json<AdminUserDto>, AppError> {
    if body.role != "user" && body.role != "admin" {
        return Err(AppError::BadRequest(
            "Role must be 'user' or 'admin'".into(),
        ));
    }

    let user = sqlx::query_as!(
        AdminUserDto,
        r#"UPDATE users SET role = $1::user_role
           WHERE id = $2
           RETURNING id, email, name, role::text as "role!", email_verified"#,
        body.role,
        user_id,
    )
    .fetch_one(&state.db)
    .await?;

    Ok(Json(user))
}

pub fn router() -> Router<AppState> {
    Router::new().route("/admin/users", get(list_users)).route(
        "/admin/users/{id}/role",
        axum::routing::put(update_user_role),
    )
}
