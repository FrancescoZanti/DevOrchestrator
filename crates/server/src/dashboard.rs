use axum::{
    Router,
    extract::{Path, State},
    http::{StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::get,
};
use std::{collections::HashMap, fs, path::PathBuf, sync::Arc};

type Assets = Arc<HashMap<String, (&'static str, axum::body::Bytes)>>;
pub fn serve(app: Router) -> std::io::Result<Router> {
    let Some(dir) = std::env::var_os("DEVORCH_WEB") else {
        return Ok(app);
    };
    let dir = PathBuf::from(dir);
    let index = fs::read_to_string(dir.join("index.html"))?;
    let mut assets = HashMap::new();
    for entry in fs::read_dir(dir.join("assets"))? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let file = entry.file_name().to_string_lossy().into_owned();
        let mime = if file.ends_with(".js") {
            "text/javascript"
        } else if file.ends_with(".css") {
            "text/css"
        } else {
            continue;
        };
        if index.contains(&format!("/assets/{file}\"")) {
            assets.insert(file, (mime, fs::read(entry.path())?.into()));
        }
    }
    if assets.is_empty() {
        return Err(std::io::Error::other("Missing frontend assets"));
    }
    let ui = Router::new()
        .route("/", get(move || async move { Html(index) }))
        .route("/assets/{file}", get(asset))
        .with_state(Arc::new(assets));
    Ok(app.merge(ui).layer(axum::middleware::map_response(headers)))
}
async fn asset(State(files): State<Assets>, Path(file): Path<String>) -> Response {
    match files.get(&file) {
        Some((mime, data)) => ([(header::CONTENT_TYPE, *mime)], data.clone()).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
async fn headers(mut response: Response) -> Response {
    let h = response.headers_mut();
    h.insert(header::CONTENT_SECURITY_POLICY,"default-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'; object-src 'none'".parse().unwrap());
    h.insert(header::X_CONTENT_TYPE_OPTIONS, "nosniff".parse().unwrap());
    h.insert(header::REFERRER_POLICY, "no-referrer".parse().unwrap());
    response
}
