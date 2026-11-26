use crate::Config;
use sqlx::SqlitePool;
use std::{collections::HashMap, sync::Arc};
use tokio::sync::{Mutex, Semaphore};
#[derive(Clone)]
pub struct AppState {
    pub(crate) db: SqlitePool,
    pub(crate) config: Arc<Config>,
    pub(crate) semaphore: Arc<Semaphore>,
    pub(crate) processes: Arc<Mutex<HashMap<String, u32>>>,
}
