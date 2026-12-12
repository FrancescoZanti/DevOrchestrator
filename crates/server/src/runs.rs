use crate::provider::{Codex, Copilot, Provider};
use axum::{
    Json, Router,
    extract::{Path, Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{
        Response, Sse,
        sse::{Event, KeepAlive},
    },
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::{convert::Infallible, env, path::PathBuf, sync::Arc, time::Duration};
use subtle::ConstantTimeEq;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;

#[derive(Clone)]
pub struct Engine {
    pub pool: SqlitePool,
    pub root: PathBuf,
    pub providers: Vec<Arc<dyn Provider>>,
    pub autonomous: bool,
    pub workers: usize,
    pub timeout: Duration,
    token: Arc<str>,
}

impl Engine {
    pub fn configured(pool: SqlitePool) -> Result<Option<Self>, Box<dyn std::error::Error>> {
        let mut providers: Vec<Arc<dyn Provider>> = vec![];
        for key in ["DEVORCH_CODEX", "DEVORCH_COPILOT"] {
            if let Some(value) = env::var_os(key) {
                let binary = PathBuf::from(value);
                if !binary.is_absolute() || !binary.is_file() {
                    return Err(format!("Invalid {key} path").into());
                }
                let path = binary.canonicalize()?;
                if key == "DEVORCH_CODEX" {
                    providers.push(Arc::new(Codex(path)))
                } else {
                    providers.push(Arc::new(Copilot(path)))
                }
            }
        }
        let root = match env::var_os("DEVORCH_ROOT") {
            Some(path) => PathBuf::from(path),
            None if providers.is_empty() => env::current_dir()?,
            None => return Err("Set DEVORCH_ROOT before enabling CLI execution".into()),
        };
        let token = crate::access::token()?;
        let workers = env::var("DEVORCH_WORKERS")
            .unwrap_or_else(|_| "1".into())
            .parse()?;
        let seconds = env::var("DEVORCH_TIMEOUT")
            .unwrap_or_else(|_| "300".into())
            .parse()?;
        if !root.is_absolute()
            || !root.is_dir()
            || root.canonicalize()?.parent().is_none()
            || token.len() < 32
            || !token.bytes().all(|c| c.is_ascii_graphic())
            || !(1..=4).contains(&workers)
            || !(1..=3600).contains(&seconds)
        {
            return Err("Invalid execution configuration. Check README.md".into());
        }
        Ok(Some(Self {
            pool,
            root: root.canonicalize()?,
            providers,
            autonomous: env::var("DEVORCH_AUTONOMOUS").as_deref() == Ok("1"),
            workers,
            timeout: Duration::from_secs(seconds),
            token: token.into(),
        }))
    }
    pub fn allowed(&self, path: &str) -> bool {
        let dir = std::path::Path::new(path);
        dir.starts_with(&self.root) && dir.is_dir() && dir.canonicalize().is_ok_and(|p| p == dir)
    }
}

async fn authorize(
    State(engine): State<Engine>,
    req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let value = req
        .headers()
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .unwrap_or("");
    if req.extensions().get::<crate::mobile::Owner>().is_none()
        && !bool::from(value.as_bytes().ct_eq(engine.token.as_bytes()))
    {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let mut response = next.run(req).await;
    response
        .headers_mut()
        .insert("cache-control", "no-store".parse().unwrap());
    Ok(response)
}

pub fn protect(app: Router, engine: Engine) -> Router {
    let routes = Router::new()
        .route("/api/history", get(crate::delivery::history))
        .route("/api/changes", get(crate::delivery::changes))
        .route("/api/changes/{id}", post(crate::delivery::decision))
        .route("/api/metrics", get(crate::monitor::metrics))
        .route("/api/activity", get(crate::monitor::activity))
        .route("/api/projects/{id}/git", get(crate::monitor::git))
        .route("/api/runs", get(list).post(request))
        .route("/api/runs/{id}/{action}", post(decide))
        .route("/api/runs/{id}/events", get(events))
        .with_state(engine.clone());
    app.merge(routes)
        .layer(middleware::from_fn_with_state(engine, authorize))
}

#[derive(sqlx::FromRow, Serialize)]
pub struct Run {
    pub id: i64,
    pub task_id: i64,
    pub project_id: i64,
    pub kind: String,
    depends_on: Option<i64>,
    pub path: String,
    pub prompt: String,
    pub provider: String,
    mode: String,
    usage_json: Option<String>,
    state: String,
    created_at: String,
    approved_at: Option<String>,
    started_at: Option<String>,
    finished_at: Option<String>,
    exit_code: Option<i64>,
    detail: Option<String>,
}
type Error = (StatusCode, &'static str);
fn db(e: sqlx::Error) -> Error {
    if e.as_database_error()
        .is_some_and(|e| e.is_unique_violation())
    {
        return (
            StatusCode::CONFLICT,
            "This task already has an active request.",
        );
    }
    tracing::error!(%e,"Run database failure");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "Run storage unavailable.",
    )
}

async fn list(State(e): State<Engine>) -> Result<Json<Vec<Run>>, Error> {
    sqlx::query_as("SELECT * FROM runs WHERE finished_at IS NULL OR id IN (SELECT id FROM runs WHERE finished_at IS NOT NULL ORDER BY id DESC LIMIT 20) ORDER BY id DESC")
 .fetch_all(&e.pool).await.map(Json).map_err(db)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewRun {
    task_id: i64,
    provider: Option<String>,
    kind: Option<String>,
    depends_on: Option<i64>,
    mode: Option<String>,
    approved_prompt: Option<String>,
    approved_path: Option<String>,
}
async fn request(
    State(e): State<Engine>,
    Json(body): Json<NewRun>,
) -> Result<(StatusCode, Json<Run>), Error> {
    let (project_id,path,title,description):(i64,String,String,String)=sqlx::query_as("SELECT p.id,p.path,t.title,t.description FROM projects p JOIN tasks t ON p.id=t.project_id WHERE t.id=?")
 .bind(body.task_id).fetch_optional(&e.pool).await.map_err(db)?.ok_or((StatusCode::NOT_FOUND,"Task missing."))?;
    if !e.allowed(&path) {
        return Err((
            StatusCode::BAD_REQUEST,
            "Directory unavailable or outside the configured root.",
        ));
    }
    let prompt = format!("{title}\n\n{description}");
    if prompt.len() > 16384 {
        return Err((StatusCode::BAD_REQUEST, "Task exceeds 16 KiB."));
    }
    let provider = e
        .providers
        .iter()
        .find(|p| body.provider.as_deref().is_none_or(|name| name == p.name()))
        .ok_or((StatusCode::BAD_REQUEST, "Provider not enabled."))?;
    let mode = body.mode.as_deref().unwrap_or("assisted");
    let kind = body.kind.as_deref().unwrap_or("review");
    if !matches!(kind, "review" | "change" | "plan") || (kind != "review" && mode != "assisted") {
        return Err((
            StatusCode::BAD_REQUEST,
            "Plans and changes require assisted mode.",
        ));
    }
    if kind == "change" && (provider.name() != "codex" || !crate::delivery::enabled(&e)) {
        return Err((StatusCode::BAD_REQUEST, "Change workflow unavailable."));
    }
    if let Some(parent) = body.depends_on {
        let valid=sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM runs WHERE id=? AND project_id=? AND state IN ('pending','queued','running','succeeded'))").bind(parent).bind(project_id).fetch_one(&e.pool).await.map_err(db)?;
        if !valid {
            return Err((
                StatusCode::BAD_REQUEST,
                "Select an eligible prerequisite in this project.",
            ));
        }
    }
    let auto = match mode {
        "assisted" => false,
        "autonomous"
            if e.autonomous
                && body.provider.is_some()
                && body.approved_prompt.as_ref() == Some(&prompt)
                && body.approved_path.as_ref() == Some(&path) =>
        {
            true
        }
        _ => {
            return Err((
                StatusCode::FORBIDDEN,
                "Autonomous mode disabled or approval snapshot does not match.",
            ));
        }
    };
    let run=sqlx::query_as("INSERT INTO runs(task_id,project_id,path,prompt,provider,mode,kind,depends_on,state,approved_at,queue_order)
 SELECT ?,?,?,?,?,?,?,?,CASE WHEN ? THEN 'queued' ELSE 'pending' END,
 CASE WHEN ? THEN CURRENT_TIMESTAMP END,CASE WHEN ? THEN (SELECT COALESCE(MAX(queue_order),0)+1 FROM runs) END
 WHERE EXISTS(SELECT 1 FROM tasks WHERE id=?) AND (SELECT COUNT(*) FROM runs WHERE finished_at IS NULL)<64 RETURNING *")
 .bind(body.task_id).bind(project_id).bind(path).bind(prompt).bind(provider.name()).bind(mode).bind(kind).bind(body.depends_on).bind(auto).bind(auto).bind(auto).bind(body.task_id)
 .fetch_optional(&e.pool).await.map_err(db)?.ok_or((StatusCode::CONFLICT,"Queue full or task missing."))?;
    Ok((StatusCode::CREATED, Json(run)))
}

#[derive(Deserialize)]
struct Decision {
    confirm: bool,
}
async fn decide(
    State(e): State<Engine>,
    Path((id, action)): Path<(i64, String)>,
    Json(body): Json<Decision>,
) -> Result<StatusCode, Error> {
    if !body.confirm {
        return Err((StatusCode::BAD_REQUEST, "Confirmation required."));
    }
    let query = match action.as_str() {
        "approve" => {
            "UPDATE runs SET state='queued',approved_at=CURRENT_TIMESTAMP,queue_order=(SELECT COALESCE(MAX(queue_order),0)+1 FROM runs) WHERE id=? AND state='pending' AND EXISTS (SELECT 1 FROM tasks t JOIN projects p ON p.id=t.project_id WHERE t.id=runs.task_id AND p.path=runs.path AND t.title||char(10)||char(10)||t.description=runs.prompt)"
        }
        "reject" => {
            "UPDATE runs SET state='rejected',finished_at=CURRENT_TIMESTAMP WHERE id=? AND state='pending'"
        }
        "cancel" => {
            "UPDATE runs SET state=CASE WHEN state='running' THEN 'cancelling' ELSE 'cancelled' END,finished_at=CASE WHEN state='running' THEN NULL ELSE CURRENT_TIMESTAMP END WHERE id=? AND state IN ('pending','queued','running')"
        }
        _ => return Err((StatusCode::NOT_FOUND, "Unknown action.")),
    };
    if sqlx::query(query)
        .bind(id)
        .execute(&e.pool)
        .await
        .map_err(db)?
        .rows_affected()
        != 1
    {
        return Err((
            StatusCode::CONFLICT,
            "State or task changed. Refresh and request a new review.",
        ));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(sqlx::FromRow, Serialize)]
struct Log {
    id: i64,
    channel: String,
    content: String,
}
async fn events(
    State(e): State<Engine>,
    Path(id): Path<i64>,
) -> Result<impl axum::response::IntoResponse, Error> {
    if sqlx::query("SELECT id FROM runs WHERE id=?")
        .bind(id)
        .fetch_optional(&e.pool)
        .await
        .map_err(db)?
        .is_none()
    {
        return Err((StatusCode::NOT_FOUND, "Run missing."));
    }
    let (tx, rx) = mpsc::channel::<Result<Event, Infallible>>(16);
    tokio::spawn(async move {
        let mut cursor = 0;
        while !tx.is_closed() {
            let Ok(done) = sqlx::query_scalar::<_, bool>(
                "SELECT finished_at IS NOT NULL FROM runs WHERE id=?",
            )
            .bind(id)
            .fetch_one(&e.pool)
            .await
            else {
                break;
            };
            let Ok(rows) = sqlx::query_as::<_, Log>(
                "SELECT * FROM run_logs WHERE run_id=? AND id>? ORDER BY id LIMIT 32",
            )
            .bind(id)
            .bind(cursor)
            .fetch_all(&e.pool)
            .await
            else {
                break;
            };
            let full = rows.len() == 32;
            for log in rows {
                cursor = log.id;
                let Ok(event) = Event::default().id(cursor.to_string()).json_data(log) else {
                    return;
                };
                if tx.send(Ok(event)).await.is_err() {
                    return;
                }
            }
            if full {
                continue;
            }
            if done {
                let _ = tx
                    .send(Ok(Event::default().event("end").data("complete")))
                    .await;
                break;
            }
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
    });
    Ok(Sse::new(ReceiverStream::new(rx)).keep_alive(KeepAlive::default()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;
    #[tokio::test]
    async fn protected_routes_fail_closed() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!().run(&pool).await.unwrap();
        let request = || Request::get("/api/runs").body(Body::empty()).unwrap();
        assert_eq!(
            crate::app(pool.clone(), None)
                .oneshot(request())
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );
        let engine = Engine {
            pool: pool.clone(),
            root: PathBuf::from("/tmp"),
            providers: vec![Arc::new(Codex(PathBuf::from("/unconfigured")))],
            autonomous: false,
            workers: 1,
            timeout: Duration::from_secs(5),
            token: "x".repeat(32).into(),
        };
        let router = crate::app(pool, Some(engine));
        for path in [
            "/api/projects",
            "/api/runs",
            "/api/runs/1/events",
            "/api/metrics",
            "/api/activity",
            "/api/projects/1/git",
        ] {
            let req = Request::get(path).body(Body::empty()).unwrap();
            assert_eq!(
                router.clone().oneshot(req).await.unwrap().status(),
                StatusCode::UNAUTHORIZED
            );
        }
        for path in ["/api/runs", "/api/runs/1/approve", "/api/runs/1/cancel"] {
            let req = Request::post(path).body(Body::empty()).unwrap();
            assert_eq!(
                router.clone().oneshot(req).await.unwrap().status(),
                StatusCode::UNAUTHORIZED
            );
        }
        let req = Request::get("/api/runs")
            .header("authorization", format!("Bearer {}", "x".repeat(32)))
            .body(Body::empty())
            .unwrap();
        assert_eq!(router.oneshot(req).await.unwrap().status(), StatusCode::OK);
    }
}
