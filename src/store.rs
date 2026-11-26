use crate::{ApiError, AppState};
use serde::Serialize;
use sqlx::FromRow;
use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Serialize, FromRow)]
pub struct Job {
    id: String,
    status: String,
    repository: String,
    image: String,
    command_json: String,
    created_at: i64,
    started_at: Option<i64>,
    finished_at: Option<i64>,
    exit_code: Option<i64>,
    error: Option<String>,
    cancel_requested: i64,
}
pub(crate) fn job_dir(s: &AppState, id: &str) -> PathBuf {
    s.config.data_dir.join("jobs").join(id)
}
pub(crate) fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
pub(crate) async fn ensure_job(s: &AppState, id: &str) -> Result<(), ApiError> {
    if sqlx::query_scalar::<_, i64>("SELECT count(*) FROM jobs WHERE id=?")
        .bind(id)
        .fetch_one(&s.db)
        .await?
        == 0
    {
        Err(ApiError::NotFound)
    } else {
        Ok(())
    }
}
