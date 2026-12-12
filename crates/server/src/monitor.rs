use crate::runs::Engine;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::{process::Stdio, time::Duration};
use tokio::process::Command;

fn kb(file: &str, key: &str) -> Option<u64> {
    std::fs::read_to_string(file)
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix(key))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

pub async fn metrics(State(e): State<Engine>) -> Result<Json<Value>, StatusCode> {
    let (active,queued,finished):(i64,i64,i64)=sqlx::query_as("SELECT count(*) FILTER(WHERE state IN ('running','cancelling')),count(*) FILTER(WHERE state='queued'),count(finished_at) FROM runs").fetch_one(&e.pool).await.map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(json!({
    "providers":e.providers.iter().map(|p|p.name()).collect::<Vec<_>>(),
    "changes":crate::delivery::enabled(&e),"workers":e.workers,"timeout":e.timeout.as_secs(),"autonomous":e.autonomous,
    "active":active,"queued":queued,"finished":finished,
    "server_kib":kb("/proc/self/status","VmRSS:"),"available_kib":kb("/proc/meminfo","MemAvailable:"),
    "load":std::fs::read_to_string("/proc/loadavg").ok().and_then(|v|v.split_whitespace().next()?.parse::<f64>().ok()),
    "db_bytes":std::fs::metadata("devorchestrator.sqlite").ok().map(|m|m.len())
    })))
}

#[derive(sqlx::FromRow, Serialize)]
struct Activity {
    id: i64,
    project_id: i64,
    task_id: i64,
    provider: String,
    mode: String,
    state: String,
    created_at: String,
    started_at: Option<String>,
    finished_at: Option<String>,
}
pub async fn activity(State(e): State<Engine>) -> Result<Json<Value>, StatusCode> {
    let rows=sqlx::query_as::<_,Activity>("SELECT id,project_id,task_id,provider,mode,state,created_at,started_at,finished_at FROM runs ORDER BY id DESC LIMIT 100").fetch_all(&e.pool).await.map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(json!({"version":1,"runs":rows})))
}

pub async fn git(State(e): State<Engine>, Path(id): Path<i64>) -> Result<Json<Value>, StatusCode> {
    let directory = sqlx::query_scalar::<_, String>("SELECT path FROM projects WHERE id=?")
        .bind(id)
        .fetch_optional(&e.pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;
    if !e.allowed(&directory) {
        return Err(StatusCode::FORBIDDEN);
    }
    if !std::path::Path::new(&directory).join(".git").exists() {
        return Ok(Json(json!({"repository":false})));
    }
    let output = tokio::time::timeout(
        Duration::from_secs(8),
        Command::new("/usr/bin/git")
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_ALLOW_PROTOCOL", "")
            .current_dir(directory)
            .stdin(Stdio::null())
            .kill_on_drop(true)
            .args([
                "--no-optional-locks",
                "-c",
                "core.fsmonitor=false",
                "-c",
                "core.hooksPath=/dev/null",
                "status",
                "--porcelain=v2",
                "--branch",
                "--no-ahead-behind",
                "--ignore-submodules=all",
                "-z",
            ])
            .output(),
    )
    .await
    .map_err(|_| StatusCode::GATEWAY_TIMEOUT)?
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if !output.status.success() {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut branch = None;
    let mut commit = None;
    let mut changed = 0;
    let mut records = text.split('\0');
    while let Some(record) = records.next() {
        if let Some(name) = record.strip_prefix("# branch.head ") {
            branch = Some(name)
        } else if let Some(hash) = record.strip_prefix("# branch.oid ") {
            commit = Some(hash)
        } else if !record.starts_with('#') && !record.is_empty() {
            changed += 1;
            if record.starts_with("2 ") {
                records.next();
            }
        }
    }
    Ok(Json(
        json!({"repository":true,"branch":branch,"commit":commit,"changed":changed}),
    ))
}

pub async fn usage(pool: &sqlx::SqlitePool, id: i64) -> Option<String> {
    let chunks = sqlx::query_scalar::<_, String>(
        "SELECT content FROM run_logs WHERE run_id=? AND channel='stdout' ORDER BY id",
    )
    .bind(id)
    .fetch_all(pool)
    .await
    .ok()?;
    let output = chunks.concat();
    for line in output.lines().rev() {
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if event["type"] == "turn.completed" && event["usage"].is_object() {
            return Some(event["usage"].to_string());
        }
        if event["type"] == "result" && event["usage"].is_object() {
            return Some(event["usage"].to_string());
        }
    }
    None
}
