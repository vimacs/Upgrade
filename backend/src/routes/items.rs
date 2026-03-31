use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::AppState;
use crate::auth::AuthUser;
use crate::errors::AppError;
use crate::pagination::{PaginatedResponse, PaginationParams};
use crate::ws;

// ── DTOs ────────────────────────────────────────────────────────────

#[derive(Serialize, ToSchema)]
pub struct ItemDto {
    pub id: Uuid,
    pub title: String,
    pub description: String,
    pub completed: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateItem {
    pub title: String,
    pub description: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateItem {
    pub title: Option<String>,
    pub description: Option<String>,
    pub completed: Option<bool>,
}

#[derive(Deserialize)]
pub struct ItemFilters {
    pub page: Option<i64>,
    pub per_page: Option<i64>,
    pub q: Option<String>,
    pub completed: Option<bool>,
    pub sort: Option<String>,
}

// ── Handlers ────────────────────────────────────────────────────────

#[utoipa::path(
    get,
    path = "/api/items",
    params(
        ("page" = Option<i64>, Query, description = "Page number (default 1)"),
        ("per_page" = Option<i64>, Query, description = "Items per page (default 20, max 100)"),
        ("q" = Option<String>, Query, description = "Full-text search query"),
        ("completed" = Option<bool>, Query, description = "Filter by completed status"),
        ("sort" = Option<String>, Query, description = "Sort: created_at, updated_at, title (prefix with - for desc)"),
    ),
    responses(
        (status = 200, description = "Paginated list of items"),
    ),
    security(("bearer" = []))
)]
pub async fn list_items(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Query(filters): Query<ItemFilters>,
) -> Result<Json<PaginatedResponse<ItemDto>>, AppError> {
    let pagination = PaginationParams {
        page: filters.page,
        per_page: filters.per_page,
    };

    // Parse sort
    let (sort_col, sort_dir) = parse_sort(&filters.sort);

    // Build dynamic query based on filters
    let search_query = filters.q.as_deref().unwrap_or("").trim();
    let has_search = !search_query.is_empty();
    let ts_query = if has_search {
        search_query
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" & ")
    } else {
        String::new()
    };

    // Count query
    let total: i64 = if has_search {
        sqlx::query_scalar!(
            r#"SELECT COUNT(*) as "count!" FROM items
               WHERE owner_id = $1
               AND ($2::bool IS NULL OR completed = $2)
               AND search_vector @@ to_tsquery('english', $3)"#,
            user_id,
            filters.completed,
            ts_query,
        )
        .fetch_one(&state.db)
        .await?
    } else {
        sqlx::query_scalar!(
            r#"SELECT COUNT(*) as "count!" FROM items
               WHERE owner_id = $1
               AND ($2::bool IS NULL OR completed = $2)"#,
            user_id,
            filters.completed,
        )
        .fetch_one(&state.db)
        .await?
    };

    // Data query — using raw SQL for dynamic ORDER BY
    let order_clause = format!("{} {}", sort_col, sort_dir);
    let query = if has_search {
        format!(
            r#"SELECT id, title, description, completed, created_at, updated_at
               FROM items
               WHERE owner_id = $1
               AND ($2::bool IS NULL OR completed = $2)
               AND search_vector @@ to_tsquery('english', $3)
               ORDER BY {}
               LIMIT $4 OFFSET $5"#,
            order_clause
        )
    } else {
        format!(
            r#"SELECT id, title, description, completed, created_at, updated_at
               FROM items
               WHERE owner_id = $1
               AND ($2::bool IS NULL OR completed = $2)
               ORDER BY {}
               LIMIT $3 OFFSET $4"#,
            order_clause
        )
    };

    let items: Vec<ItemDto> = if has_search {
        sqlx::query_as::<_, ItemRow>(&query)
            .bind(user_id)
            .bind(filters.completed)
            .bind(&ts_query)
            .bind(pagination.per_page())
            .bind(pagination.offset())
            .fetch_all(&state.db)
            .await?
            .into_iter()
            .map(ItemDto::from)
            .collect()
    } else {
        sqlx::query_as::<_, ItemRow>(&query)
            .bind(user_id)
            .bind(filters.completed)
            .bind(pagination.per_page())
            .bind(pagination.offset())
            .fetch_all(&state.db)
            .await?
            .into_iter()
            .map(ItemDto::from)
            .collect()
    };

    Ok(Json(PaginatedResponse::new(items, total, &pagination)))
}

#[derive(sqlx::FromRow)]
struct ItemRow {
    id: Uuid,
    title: String,
    description: String,
    completed: bool,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<ItemRow> for ItemDto {
    fn from(r: ItemRow) -> Self {
        Self {
            id: r.id,
            title: r.title,
            description: r.description,
            completed: r.completed,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

fn parse_sort(sort: &Option<String>) -> (&str, &str) {
    let s = sort.as_deref().unwrap_or("-created_at");
    let (dir, col) = if let Some(col) = s.strip_prefix('-') {
        ("DESC", col)
    } else {
        ("ASC", s)
    };
    let col = match col {
        "title" => "title",
        "updated_at" => "updated_at",
        "created_at" => "created_at",
        _ => "created_at",
    };
    (col, dir)
}

#[utoipa::path(
    get,
    path = "/api/items/{id}",
    params(("id" = Uuid, Path, description = "Item ID")),
    responses(
        (status = 200, description = "Item details", body = ItemDto),
        (status = 404, description = "Not found"),
    ),
    security(("bearer" = []))
)]
pub async fn get_item(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(item_id): Path<Uuid>,
) -> Result<Json<ItemDto>, AppError> {
    let item = sqlx::query_as!(
        ItemDto,
        r#"SELECT id, title, description, completed, created_at, updated_at
           FROM items WHERE id = $1 AND owner_id = $2"#,
        item_id,
        user_id,
    )
    .fetch_one(&state.db)
    .await?;

    Ok(Json(item))
}

#[utoipa::path(
    post,
    path = "/api/items",
    request_body = CreateItem,
    responses(
        (status = 200, description = "Item created", body = ItemDto),
        (status = 400, description = "Validation error"),
    ),
    security(("bearer" = []))
)]
pub async fn create_item(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Json(body): Json<CreateItem>,
) -> Result<Json<ItemDto>, AppError> {
    if body.title.is_empty() {
        return Err(AppError::BadRequest("Title is required".into()));
    }

    let item = sqlx::query_as!(
        ItemDto,
        r#"INSERT INTO items (owner_id, title, description)
           VALUES ($1, $2, $3)
           RETURNING id, title, description, completed, created_at, updated_at"#,
        user_id,
        body.title,
        body.description.unwrap_or_default(),
    )
    .fetch_one(&state.db)
    .await?;

    ws::broadcast_event(
        &state.ws_broadcast,
        "item:created",
        serde_json::json!({ "id": item.id, "title": item.title }),
    );

    Ok(Json(item))
}

#[utoipa::path(
    put,
    path = "/api/items/{id}",
    params(("id" = Uuid, Path, description = "Item ID")),
    request_body = UpdateItem,
    responses(
        (status = 200, description = "Item updated", body = ItemDto),
        (status = 404, description = "Not found"),
    ),
    security(("bearer" = []))
)]
pub async fn update_item(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(item_id): Path<Uuid>,
    Json(body): Json<UpdateItem>,
) -> Result<Json<ItemDto>, AppError> {
    let item = sqlx::query_as!(
        ItemDto,
        r#"UPDATE items
           SET title       = COALESCE($1, title),
               description = COALESCE($2, description),
               completed   = COALESCE($3, completed),
               updated_at  = now()
           WHERE id = $4 AND owner_id = $5
           RETURNING id, title, description, completed, created_at, updated_at"#,
        body.title,
        body.description,
        body.completed,
        item_id,
        user_id,
    )
    .fetch_one(&state.db)
    .await?;

    ws::broadcast_event(
        &state.ws_broadcast,
        "item:updated",
        serde_json::json!({ "id": item.id }),
    );

    Ok(Json(item))
}

#[utoipa::path(
    delete,
    path = "/api/items/{id}",
    params(("id" = Uuid, Path, description = "Item ID")),
    responses(
        (status = 200, description = "Item deleted"),
        (status = 404, description = "Not found"),
    ),
    security(("bearer" = []))
)]
pub async fn delete_item(
    State(state): State<AppState>,
    AuthUser(user_id): AuthUser,
    Path(item_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let result = sqlx::query!(
        r#"DELETE FROM items WHERE id = $1 AND owner_id = $2"#,
        item_id,
        user_id,
    )
    .execute(&state.db)
    .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }

    ws::broadcast_event(
        &state.ws_broadcast,
        "item:deleted",
        serde_json::json!({ "id": item_id }),
    );

    Ok(Json(serde_json::json!({ "deleted": true })))
}

// ── Router ──────────────────────────────────────────────────────────

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/items", get(list_items).post(create_item))
        .route(
            "/items/{id}",
            get(get_item).put(update_item).delete(delete_item),
        )
}
