use crate::{
    artifact::{collect_files, safe_relative},
    runner::run_job,
    store::{ensure_job, job_dir, now, Job},
    ApiError, AppState, Config, NewJob,
};
use axum::{
    body::Body,
    extract::{ConnectInfo, Path, State},
    http::{header, HeaderMap, Request, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use sqlx::sqlite::SqlitePoolOptions;
use std::{net::SocketAddr, sync::Arc};
use tokio::{fs, process::Command, sync::Semaphore};
use tower_http::trace::TraceLayer;
use uuid::Uuid;

pub async fn build(config: Config) -> Result<(Router, AppState), crate::anyhowless::Error> {
    fs::create_dir_all(&config.data_dir).await?;
    let db = SqlitePoolOptions::new()
        .max_connections(5)
        .connect(&config.database_url)
        .await?;
    sqlx::query("CREATE TABLE IF NOT EXISTS jobs (id TEXT PRIMARY KEY,status TEXT NOT NULL,repository TEXT NOT NULL,image TEXT NOT NULL,command_json TEXT NOT NULL,spec_json TEXT NOT NULL,created_at INTEGER NOT NULL,started_at INTEGER,finished_at INTEGER,exit_code INTEGER,error TEXT,cancel_requested INTEGER NOT NULL DEFAULT 0)").execute(&db).await?;
    sqlx::query("UPDATE jobs SET status='failed', finished_at=?, error='service restarted' WHERE status IN ('queued','running')").bind(now()).execute(&db).await?;
    let concurrency = config.concurrency;
    let state = AppState {
        db,
        config: Arc::new(config),
        semaphore: Arc::new(Semaphore::new(concurrency.max(1))),
        processes: Default::default(),
    };
    let protected = Router::new()
        .route("/jobs", post(create_job))
        .route("/jobs/{id}", get(get_job).delete(cancel_job))
        .route("/jobs/{id}/logs", get(logs))
        .route("/jobs/{id}/artifacts", get(list_artifacts))
        .route("/jobs/{id}/artifacts/{*path}", get(download_artifact))
        .route_layer(middleware::from_fn_with_state(state.clone(), auth));
    let app = Router::new()
        .route("/health", get(health))
        .merge(protected)
        .with_state(state.clone())
        .layer(TraceLayer::new_for_http());
    Ok((app, state))
}

async fn auth(
    State(s): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    req: Request<Body>,
    next: Next,
) -> Response {
    let key_ok = headers
        .get("X-ApiKey")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| constant_time_eq(v.as_bytes(), s.config.api_key.as_bytes()));
    let ip_ok = s
        .config
        .allowed_ips
        .as_ref()
        .is_none_or(|ips| ips.contains(&peer.ip()));
    if !key_ok || !ip_ok {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    next.run(req).await
}
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut d = a.len() ^ b.len();
    for i in 0..a.len().max(b.len()) {
        d |= a.get(i).copied().unwrap_or(0) as usize ^ b.get(i).copied().unwrap_or(0) as usize;
    }
    d == 0
}
async fn health(State(s): State<AppState>) -> impl IntoResponse {
    match sqlx::query_scalar::<_, i64>("SELECT 1")
        .fetch_one(&s.db)
        .await
    {
        Ok(_) => (StatusCode::OK, "ok"),
        Err(_) => (StatusCode::SERVICE_UNAVAILABLE, "database unavailable"),
    }
}

async fn create_job(
    State(s): State<AppState>,
    Json(spec): Json<NewJob>,
) -> Result<(StatusCode, Json<serde_json::Value>), ApiError> {
    spec.source.validate()?;
    spec.build.validate()?;
    spec.target.validate()?;
    let url = spec.source.url();
    let image = spec.build.image();
    let id = Uuid::new_v4().to_string();
    let created = now();
    sqlx::query("INSERT INTO jobs(id,status,repository,image,command_json,spec_json,created_at) VALUES(?,'queued',?,?,?,?,?)").bind(&id).bind(url).bind(image).bind(serde_json::to_string(&spec.build)?).bind(serde_json::to_string(&spec)?).bind(created).execute(&s.db).await?;
    let state = s.clone();
    let task_id = id.clone();
    tokio::spawn(async move {
        run_job(state, task_id, spec).await;
    });
    Ok((
        StatusCode::ACCEPTED,
        Json(serde_json::json!({"id":id,"status":"queued"})),
    ))
}
async fn get_job(State(s): State<AppState>, Path(id): Path<String>) -> Result<Json<Job>, ApiError> {
    Ok(Json(sqlx::query_as("SELECT id,status,repository,image,command_json,created_at,started_at,finished_at,exit_code,error,cancel_requested FROM jobs WHERE id=?").bind(id).fetch_optional(&s.db).await?.ok_or(ApiError::NotFound)?))
}
async fn cancel_job(
    State(s): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let changed = sqlx::query("UPDATE jobs SET cancel_requested=1,status=CASE WHEN status='queued' THEN 'cancelled' ELSE status END,finished_at=CASE WHEN status='queued' THEN ? ELSE finished_at END WHERE id=? AND status IN ('queued','running')").bind(now()).bind(&id).execute(&s.db).await?.rows_affected();
    if changed == 0 {
        return Err(ApiError::NotFound);
    }
    if let Some(pid) = s.processes.lock().await.get(&id).copied() {
        let _ = Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .status()
            .await;
    }
    Ok(StatusCode::ACCEPTED)
}
async fn logs(State(s): State<AppState>, Path(id): Path<String>) -> Result<Response, ApiError> {
    ensure_job(&s, &id).await?;
    let bytes = fs::read(job_dir(&s, &id).join("job.log"))
        .await
        .unwrap_or_default();
    Ok(([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], bytes).into_response())
}
async fn list_artifacts(
    State(s): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Vec<String>>, ApiError> {
    ensure_job(&s, &id).await?;
    let root = job_dir(&s, &id).join("artifacts");
    let mut out = Vec::new();
    collect_files(&root, &root, &mut out).await?;
    Ok(Json(out))
}
async fn download_artifact(
    State(s): State<AppState>,
    Path((id, path)): Path<(String, String)>,
) -> Result<Response, ApiError> {
    ensure_job(&s, &id).await?;
    if !safe_relative(&path) {
        return Err(ApiError::BadRequest("invalid path".into()));
    }
    let bytes = fs::read(job_dir(&s, &id).join("artifacts").join(path))
        .await
        .map_err(|_| ApiError::NotFound)?;
    Ok(([(header::CONTENT_TYPE, "application/octet-stream")], bytes).into_response())
}
