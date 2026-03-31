use axum::extract::{Multipart, Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::errors::AppError;
use crate::AppState;

const MAX_FILE_SIZE: usize = 10 * 1024 * 1024; // 10 MB

#[derive(Serialize, ToSchema)]
pub struct UploadDto {
    pub id: Uuid,
    pub filename: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub url: String,
    pub item_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[utoipa::path(
    post,
    path = "/api/uploads",
    request_body(content_type = "multipart/form-data"),
    responses(
        (status = 200, description = "File uploaded", body = UploadDto),
        (status = 400, description = "No file or too large"),
    ),
    security(("bearer" = []))
)]
pub async fn upload_file(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    mut multipart: Multipart,
) -> Result<Json<UploadDto>, AppError> {
    let mut file_data: Option<(String, String, Vec<u8>)> = None;
    let mut item_id: Option<Uuid> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(e.to_string()))?
    {
        let name = field.name().unwrap_or("").to_string();

        if name == "item_id" {
            let text = field
                .text()
                .await
                .map_err(|e| AppError::BadRequest(e.to_string()))?;
            if !text.is_empty() {
                item_id = Some(
                    text.parse()
                        .map_err(|_| AppError::BadRequest("Invalid item_id".into()))?,
                );
            }
        } else if name == "file" {
            let filename = field
                .file_name()
                .unwrap_or("upload")
                .to_string();
            let content_type = field
                .content_type()
                .unwrap_or("application/octet-stream")
                .to_string();
            let data = field
                .bytes()
                .await
                .map_err(|e| AppError::BadRequest(e.to_string()))?;

            if data.len() > MAX_FILE_SIZE {
                return Err(AppError::BadRequest(format!(
                    "File too large. Max size is {} MB",
                    MAX_FILE_SIZE / 1024 / 1024
                )));
            }

            file_data = Some((filename, content_type, data.to_vec()));
        }
    }

    let (filename, content_type, data) =
        file_data.ok_or_else(|| AppError::BadRequest("No file provided".into()))?;

    let storage_key = format!("{}/{}/{}", user_id, Uuid::new_v4(), filename);
    let url = state
        .storage
        .upload(&storage_key, &data, &content_type)
        .await
        .map_err(|e| AppError::Internal(e.into()))?;

    let size_bytes = data.len() as i64;

    let upload = sqlx::query_as!(
        UploadDto,
        r#"INSERT INTO uploads (owner_id, item_id, filename, content_type, size_bytes, storage_key, url)
           VALUES ($1, $2, $3, $4, $5, $6, $7)
           RETURNING id, filename, content_type, size_bytes, url, item_id, created_at"#,
        user_id,
        item_id,
        filename,
        content_type,
        size_bytes,
        storage_key,
        url,
    )
    .fetch_one(&state.db)
    .await?;

    Ok(Json(upload))
}

#[utoipa::path(
    get,
    path = "/api/uploads",
    responses(
        (status = 200, description = "List uploads", body = Vec<UploadDto>),
    ),
    security(("bearer" = []))
)]
pub async fn list_uploads(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
) -> Result<Json<Vec<UploadDto>>, AppError> {
    let uploads = sqlx::query_as!(
        UploadDto,
        r#"SELECT id, filename, content_type, size_bytes, url, item_id, created_at
           FROM uploads WHERE owner_id = $1 ORDER BY created_at DESC"#,
        user_id,
    )
    .fetch_all(&state.db)
    .await?;

    Ok(Json(uploads))
}

#[utoipa::path(
    delete,
    path = "/api/uploads/{id}",
    params(("id" = Uuid, Path, description = "Upload ID")),
    responses(
        (status = 200, description = "Upload deleted"),
        (status = 404, description = "Not found"),
    ),
    security(("bearer" = []))
)]
pub async fn delete_upload(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(upload_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let upload = sqlx::query!(
        r#"DELETE FROM uploads WHERE id = $1 AND owner_id = $2 RETURNING storage_key"#,
        upload_id,
        user_id,
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;

    // Best-effort delete from storage
    if let Err(e) = state.storage.delete(&upload.storage_key).await {
        tracing::warn!("Failed to delete from storage: {e}");
    }

    Ok(Json(serde_json::json!({ "deleted": true })))
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/uploads", post(upload_file).get(list_uploads))
        .route("/uploads/{id}", axum::routing::delete(delete_upload))
}
