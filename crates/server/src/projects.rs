use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::path::PathBuf;

#[derive(Deserialize)]
pub struct Registration {
    name: String,
    path: PathBuf,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Project {
    id: i64,
    name: String,
    path: String,
}

type ApiError = (StatusCode, &'static str);

fn database_error(error: sqlx::Error) -> ApiError {
    if error
        .as_database_error()
        .is_some_and(|e| e.message() == "Resolve pending changes first")
    {
        return (
            StatusCode::CONFLICT,
            "Resolve active runs and pending changes first.",
        );
    }
    if error
        .as_database_error()
        .is_some_and(|e| e.message() == "Active runs must be cancelled first")
    {
        return (
            StatusCode::CONFLICT,
            "Cancel active runs before unregistering.",
        );
    }
    if error
        .as_database_error()
        .is_some_and(|e| e.is_unique_violation())
    {
        return (StatusCode::CONFLICT, "Directory already registered.");
    }
    tracing::error!(%error, "Project database error");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "Project storage unavailable.",
    )
}

#[derive(Serialize, sqlx::FromRow)]
struct TaskCounts {
    todo: i64,
    in_progress: i64,
    done: i64,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct ListedProject {
    #[serde(flatten)]
    #[sqlx(flatten)]
    project: Project,
    #[sqlx(flatten)]
    task_counts: TaskCounts,
    #[sqlx(skip)]
    available: bool,
}

pub async fn list(State(pool): State<SqlitePool>) -> Result<Json<Vec<ListedProject>>, ApiError> {
    let mut rows: Vec<ListedProject> = sqlx::query_as(
        "SELECT p.id, p.name, p.path,
                COUNT(*) FILTER (WHERE t.status = 'todo') AS todo,
                COUNT(*) FILTER (WHERE t.status = 'in_progress') AS in_progress,
                COUNT(*) FILTER (WHERE t.status = 'done') AS done
         FROM projects p LEFT JOIN tasks t ON t.project_id = p.id
         GROUP BY p.id ORDER BY p.id DESC",
    )
    .fetch_all(&pool)
    .await
    .map_err(database_error)?;
    let projects = tokio::task::spawn_blocking(move || {
        for row in &mut rows {
            let path = std::path::Path::new(&row.project.path);
            row.available =
                path.is_dir() && path.canonicalize().is_ok_and(|resolved| resolved == path);
        }
        rows
    })
    .await
    .map_err(|_| DIRECTORY_ERROR)?;
    Ok(Json(projects))
}

const DIRECTORY_ERROR: ApiError = (StatusCode::INTERNAL_SERVER_ERROR, "Directory check failed.");
const MISSING: ApiError = (
    StatusCode::NOT_FOUND,
    "Project no longer registered. Refresh the list.",
);

fn validate_name(value: &str) -> Result<&str, ApiError> {
    let name = value.trim();
    if name.is_empty() || name.contains('\0') {
        return Err((StatusCode::BAD_REQUEST, "Enter a project name."));
    }
    Ok(name)
}

async fn directory(input: PathBuf) -> Result<String, ApiError> {
    let invalid = (
        StatusCode::BAD_REQUEST,
        "Enter an absolute path to an existing local directory.",
    );
    tokio::task::spawn_blocking(move || {
        if !input.is_absolute() {
            return None;
        }
        let path = input.canonicalize().ok()?;
        if !path.is_dir() {
            return None;
        }
        path.into_os_string().into_string().ok()
    })
    .await
    .map_err(|_| DIRECTORY_ERROR)?
    .ok_or(invalid)
}

pub async fn create(
    State(pool): State<SqlitePool>,
    Json(input): Json<Registration>,
) -> Result<(StatusCode, Json<Project>), ApiError> {
    let name = validate_name(&input.name)?;
    let path = directory(input.path).await?;
    let project =
        sqlx::query_as("INSERT INTO projects (name, path) VALUES (?, ?) RETURNING id, name, path")
            .bind(name)
            .bind(path)
            .fetch_one(&pool)
            .await
            .map_err(database_error)?;
    Ok((StatusCode::CREATED, Json(project)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    name: Option<String>,
    path: Option<PathBuf>,
}

pub async fn update(
    State(pool): State<SqlitePool>,
    Path(id): Path<i64>,
    Json(edit): Json<Edit>,
) -> Result<Json<Project>, ApiError> {
    let name = edit.name.as_deref().map(validate_name).transpose()?;
    let path = match edit.path {
        Some(path) => Some(directory(path).await?),
        None => None,
    };
    if name.is_none() && path.is_none() {
        return Err((StatusCode::BAD_REQUEST, "Provide a name or directory."));
    }
    sqlx::query_as("UPDATE projects SET name = COALESCE(?, name), path = COALESCE(?, path) WHERE id = ? RETURNING id, name, path")
        .bind(name).bind(path).bind(id).fetch_optional(&pool).await.map_err(database_error)?
        .map(Json).ok_or(MISSING)
}

#[derive(Deserialize)]
pub struct Confirmation {
    confirm: bool,
    #[serde(default)]
    delete_tasks: bool,
    name: String,
    path: String,
}

pub async fn unregister(
    State(pool): State<SqlitePool>,
    Path(id): Path<i64>,
    Json(request): Json<Confirmation>,
) -> Result<StatusCode, ApiError> {
    if !request.confirm {
        return Err((
            StatusCode::BAD_REQUEST,
            "Confirm removal from the registry.",
        ));
    }
    let result = sqlx::query("DELETE FROM projects WHERE id = ? AND name = ? AND path = ? AND (? OR NOT EXISTS (SELECT 1 FROM tasks WHERE project_id = projects.id))")
        .bind(id)
        .bind(request.name)
        .bind(request.path)
        .bind(request.delete_tasks)
        .execute(&pool)
        .await
        .map_err(database_error)?;
    if result.rows_affected() == 0 {
        return Err((
            StatusCode::CONFLICT,
            "Project changed, was removed or requires task deletion confirmation.",
        ));
    }
    Ok(StatusCode::NO_CONTENT)
}
