use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    title: String,
    description: String,
    status: String,
}

type ApiError = (StatusCode, &'static str);
const MISSING: ApiError = (StatusCode::NOT_FOUND, "Project or task no longer exists.");

impl Input {
    fn validate(&self) -> Result<(), ApiError> {
        if self.title.trim().is_empty() || self.title.contains('\0') {
            return Err((StatusCode::BAD_REQUEST, "Enter a task title."));
        }
        if !matches!(self.status.as_str(), "todo" | "in_progress" | "done") {
            return Err((StatusCode::BAD_REQUEST, "Unknown task status."));
        }
        Ok(())
    }
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Task {
    #[sqlx(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    prerequisite: Option<i64>,
    id: i64,
    project_id: i64,
    title: String,
    description: String,
    status: String,
}

fn database_error(error: sqlx::Error) -> ApiError {
    if error
        .as_database_error()
        .is_some_and(|e| e.is_foreign_key_violation())
    {
        return MISSING;
    }
    tracing::error!(%error,"Task database error");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "Task storage unavailable.",
    )
}

pub async fn list(
    State(pool): State<SqlitePool>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<Task>>, ApiError> {
    let mut conn = pool.acquire().await.map_err(database_error)?;
    sqlx::query("SELECT id FROM projects WHERE id=?")
        .bind(id)
        .fetch_optional(&mut *conn)
        .await
        .map_err(database_error)?
        .ok_or(MISSING)?;
    sqlx::query_as("SELECT tasks.*,d.prerequisite FROM tasks LEFT JOIN task_dependencies d ON tasks.id=d.task_id WHERE project_id=? ORDER BY tasks.id DESC")
        .bind(id)
        .fetch_all(&mut *conn)
        .await
        .map(Json)
        .map_err(database_error)
}

pub async fn create(
    State(pool): State<SqlitePool>,
    Path(id): Path<i64>,
    Json(input): Json<Input>,
) -> Result<(StatusCode, Json<Task>), ApiError> {
    input.validate()?;
    let task = sqlx::query_as(
        "INSERT INTO tasks(project_id,title,description,status) VALUES(?,?,?,?) RETURNING *",
    )
    .bind(id)
    .bind(input.title.trim())
    .bind(input.description)
    .bind(input.status)
    .fetch_one(&pool)
    .await
    .map_err(database_error)?;
    Ok((StatusCode::CREATED, Json(task)))
}

pub async fn update(
    State(pool): State<SqlitePool>,
    Path((id, task_id)): Path<(i64, i64)>,
    Json(input): Json<Input>,
) -> Result<Json<Task>, ApiError> {
    input.validate()?;
    sqlx::query_as(
        "UPDATE tasks SET title=?,description=?,status=? WHERE project_id=? AND id=? RETURNING *",
    )
    .bind(input.title.trim())
    .bind(input.description)
    .bind(input.status)
    .bind(id)
    .bind(task_id)
    .fetch_optional(&pool)
    .await
    .map_err(database_error)?
    .map(Json)
    .ok_or(MISSING)
}
