mod access;
mod dashboard;
mod delivery;
mod mobile;
mod monitor;
mod projects;
mod provider;
mod runs;
mod tasks;
mod worker;

use axum::{Json, Router, routing::get};
use serde::Serialize;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tokio::net::TcpListener;

#[derive(Serialize)]
struct Health {
    status: &'static str,
}

#[derive(Serialize)]
struct System {
    name: &'static str,
    execution_enabled: bool,
    version: &'static str,
}

async fn health() -> Json<Health> {
    Json(Health { status: "ok" })
}

async fn system(execution_enabled: bool) -> Json<System> {
    Json(System {
        name: "DevOrchestrator",
        execution_enabled,
        version: env!("CARGO_PKG_VERSION"),
    })
}

fn app(pool: sqlx::SqlitePool, engine: Option<runs::Engine>) -> Router {
    let private = Router::new()
        .route("/api/projects", get(projects::list).post(projects::create))
        .route(
            "/api/projects/{id}",
            axum::routing::patch(projects::update).delete(projects::unregister),
        )
        .route(
            "/api/projects/{id}/tasks",
            get(tasks::list).post(tasks::create),
        )
        .route(
            "/api/projects/{id}/tasks/{task_id}",
            axum::routing::put(tasks::update),
        )
        .with_state(pool);
    let enabled = engine.as_ref().is_some_and(|e| !e.providers.is_empty());
    let router = match engine {
        Some(e) => runs::protect(private, e),
        None => private,
    };
    router
        .route("/api/health", get(health))
        .route("/api/system", get(move || system(enabled)))
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    // Keep new SQLite files private to the service account.
    unsafe {
        libc::umask(0o077);
    }
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let db = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .custom_flags(libc::O_NOFOLLOW)
            .open("devorchestrator.sqlite")?;
        if !db.metadata()?.is_file() {
            return Err("Expected a regular SQLite file".into());
        }
        db.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    let options = SqliteConnectOptions::new()
        .filename("devorchestrator.sqlite")
        .create_if_missing(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await?;
    sqlx::migrate!().run(&pool).await?;

    let port = std::env::var("DEVORCH_PORT")
        .unwrap_or_else(|_| "3000".into())
        .parse::<u16>()?;
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    tracing::info!("Listening on http://{}", listener.local_addr()?);
    let engine = runs::Engine::configured(pool.clone())?;
    worker::recover(&pool).await?;
    let (shutdown, rx) = tokio::sync::watch::channel(false);
    let mut handles = Vec::new();
    if let Some(e) = &engine {
        for _ in 0..if e.providers.is_empty() { 0 } else { e.workers } {
            handles.push(tokio::spawn(worker::work(e.clone(), rx.clone())));
        }
    }
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let router = dashboard::serve(app(pool, engine))?;
    mobile::start(router.clone()).await?;
    let server = axum::serve(listener, router);
    let signal = async move {
        tokio::select! {_=tokio::signal::ctrl_c()=>{},_=term.recv()=>{}}
    };
    tokio::select! {result=async move{server.await}=>result?,_=signal=>{}}
    let _ = shutdown.send(true);
    for handle in handles {
        handle.await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;
    async fn test_app() -> Router {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!().run(&pool).await.unwrap();
        app(pool, None)
    }

    #[tokio::test]
    async fn health_returns_ok_json() {
        let request = Request::get("/api/health").body(Body::empty()).unwrap();
        let response = test_app().await.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["content-type"], "application/json");
        let body = to_bytes(response.into_body(), 1024).await.unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
            serde_json::json!({"status": "ok"})
        );
    }

    #[tokio::test]
    async fn health_rejects_post() {
        let request = Request::post("/api/health").body(Body::empty()).unwrap();
        let response = test_app().await.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    }

    async fn register(router: &Router, name: &str, path: &str) -> StatusCode {
        let body = serde_json::json!({"name": name, "path": path});
        let request = Request::post("/api/projects")
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        router.clone().oneshot(request).await.unwrap().status()
    }

    #[tokio::test]
    async fn registration_normalizes_and_rejects_duplicate_paths() {
        let router = test_app().await;
        let path = std::env::current_dir().unwrap().canonicalize().unwrap();
        let dir = path.to_str().unwrap();
        assert_eq!(register(&router, " Demo ", dir).await, StatusCode::CREATED);
        assert_eq!(
            register(&router, "Alias", &format!("{dir}/.")).await,
            StatusCode::CONFLICT
        );
        let request = Request::get("/api/projects").body(Body::empty()).unwrap();
        let response = router.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), 8192).await.unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&bytes).unwrap(),
            serde_json::json!([{"id":1,"name":"Demo","path":dir,"available":true,"task_counts":{"todo":0,"in_progress":0,"done":0}}])
        );
    }

    #[tokio::test]
    async fn invalid_projects_are_rejected() {
        let router = test_app().await;
        for (name, path) in [
            (" ", "/"),
            ("Demo", "."),
            ("Demo", concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")),
        ] {
            assert_eq!(register(&router, name, path).await, StatusCode::BAD_REQUEST);
        }
    }

    async fn change(router: &Router, method: &str, data: serde_json::Value) -> StatusCode {
        let request = Request::builder()
            .method(method)
            .uri("/api/projects/1")
            .header("content-type", "application/json")
            .body(Body::from(data.to_string()))
            .unwrap();
        router.clone().oneshot(request).await.unwrap().status()
    }

    #[tokio::test]
    async fn removal_requires_current_details_and_ids_are_not_reused() {
        use serde_json::json;
        let router = test_app().await;
        assert_eq!(register(&router, "Demo", "/").await, StatusCode::CREATED);
        assert_eq!(
            change(&router, "PATCH", json!({"name":" New "})).await,
            StatusCode::OK
        );
        for (name, confirm, status) in [
            ("New", false, StatusCode::BAD_REQUEST),
            ("Demo", true, StatusCode::CONFLICT),
            ("New", true, StatusCode::NO_CONTENT),
        ] {
            assert_eq!(
                change(
                    &router,
                    "DELETE",
                    json!({"name":name,"path":"/","confirm":confirm})
                )
                .await,
                status
            );
        }
        assert_eq!(register(&router, "Demo", "/").await, StatusCode::CREATED);
        assert_eq!(
            change(&router, "PATCH", json!({"name":"Stale"})).await,
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn edits_validate_paths_and_names() {
        use serde_json::json;
        let router = test_app().await;
        let dir = env!("CARGO_MANIFEST_DIR");
        assert_eq!(register(&router, "Demo", "/").await, StatusCode::CREATED);
        for data in [json!({}), json!({"name":" "}), json!({"path":"relative"})] {
            assert_eq!(
                change(&router, "PATCH", data).await,
                StatusCode::BAD_REQUEST
            );
        }
        assert_eq!(
            change(&router, "PATCH", json!({"path":dir})).await,
            StatusCode::OK
        );
        assert_eq!(register(&router, "Second", "/").await, StatusCode::CREATED);
        assert_eq!(
            change(&router, "PATCH", json!({"path":"/"})).await,
            StatusCode::CONFLICT
        );
    }

    async fn task_request(
        router: &Router,
        method: &str,
        path: &str,
        data: serde_json::Value,
        status: StatusCode,
    ) -> serde_json::Value {
        let req = Request::builder()
            .method(method)
            .uri(format!("/api/projects/{path}"))
            .header("content-type", "application/json")
            .body(Body::from(data.to_string()))
            .unwrap();
        let response = router.clone().oneshot(req).await.unwrap();
        assert_eq!(response.status(), status);
        if !status.is_success() {
            return serde_json::Value::Null;
        }
        serde_json::from_slice(&to_bytes(response.into_body(), 8192).await.unwrap()).unwrap()
    }

    #[tokio::test]
    async fn tasks_are_scoped_and_require_explicit_removal() {
        use serde_json::json;
        let router = test_app().await;
        register(&router, "A", "/").await;
        register(&router, "B", env!("CARGO_MANIFEST_DIR")).await;
        let mut data = json!({"title":" Plan ","description":"Draft","status":"todo"});
        let created = task_request(
            &router,
            "POST",
            "1/tasks",
            data.clone(),
            StatusCode::CREATED,
        )
        .await;
        assert_eq!(created["title"], "Plan");
        data["status"] = json!("done");
        task_request(
            &router,
            "PUT",
            "2/tasks/1",
            data.clone(),
            StatusCode::NOT_FOUND,
        )
        .await;
        assert_eq!(
            task_request(&router, "GET", "2/tasks", json!(null), StatusCode::OK).await,
            json!([])
        );
        let updated = task_request(&router, "PUT", "1/tasks/1", data, StatusCode::OK).await;
        assert_eq!(updated["status"], "done");
        let mut confirmation = json!({"name":"A","path":"/","confirm":true});
        assert_eq!(
            change(&router, "DELETE", confirmation.clone()).await,
            StatusCode::CONFLICT
        );
        assert_eq!(
            task_request(&router, "GET", "1/tasks", json!(null), StatusCode::OK).await,
            json!([updated])
        );
        confirmation["delete_tasks"] = json!(true);
        assert_eq!(
            change(&router, "DELETE", confirmation).await,
            StatusCode::NO_CONTENT
        );
        task_request(
            &router,
            "GET",
            "1/tasks",
            json!(null),
            StatusCode::NOT_FOUND,
        )
        .await;
    }

    #[tokio::test]
    async fn rejects_invalid_and_orphan_tasks() {
        use serde_json::json;
        let router = test_app().await;
        register(&router, "A", "/").await;
        for (title, status) in [(" ", "todo"), ("Work", "running")] {
            task_request(
                &router,
                "POST",
                "1/tasks",
                json!({"title":title,"description":"","status":status}),
                StatusCode::BAD_REQUEST,
            )
            .await;
        }
        task_request(
            &router,
            "POST",
            "9/tasks",
            json!({"title":"Work","description":"","status":"todo"}),
            StatusCode::NOT_FOUND,
        )
        .await;
    }

    #[tokio::test]
    async fn project_counts_track_status_changes_per_project() {
        use serde_json::json;
        let router = test_app().await;
        register(&router, "A", "/").await;
        register(&router, "B", env!("CARGO_MANIFEST_DIR")).await;
        for (path, status) in [
            ("1/tasks", "todo"),
            ("1/tasks", "in_progress"),
            ("1/tasks", "todo"),
            ("2/tasks", "done"),
            ("2/tasks", "done"),
        ] {
            task_request(
                &router,
                "POST",
                path,
                json!({"title":"Test","description":"","status":status}),
                StatusCode::CREATED,
            )
            .await;
        }
        task_request(
            &router,
            "PUT",
            "1/tasks/1",
            json!({"title":"Test","description":"","status":"done"}),
            StatusCode::OK,
        )
        .await;
        let response = router
            .oneshot(Request::get("/api/projects").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let projects: serde_json::Value =
            serde_json::from_slice(&to_bytes(response.into_body(), 8192).await.unwrap()).unwrap();
        assert_eq!(
            projects[0]["task_counts"],
            json!({"todo":0,"in_progress":0,"done":2})
        );
        assert_eq!(
            projects[1]["task_counts"],
            json!({"todo":1,"in_progress":1,"done":1})
        );
    }
}
