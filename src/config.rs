use std::{
    collections::HashSet,
    net::{IpAddr, SocketAddr},
    path::PathBuf,
    time::Duration,
};
#[derive(Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub api_key: String,
    pub allowed_ips: Option<HashSet<IpAddr>>,
    pub database_url: String,
    pub data_dir: PathBuf,
    pub concurrency: usize,
    pub retention: Duration,
    pub max_log_bytes: u64,
}
impl Config {
    pub fn from_env() -> Result<Self, String> {
        let get = |k: &str| std::env::var(k).map_err(|_| format!("{k} is required"));
        let allowed_ips = std::env::var("ALLOWED_IPS")
            .ok()
            .map(|v| {
                v.split(',')
                    .map(|s| s.trim().parse().map_err(|_| format!("invalid IP: {s}")))
                    .collect()
            })
            .transpose()?;
        Ok(Self {
            bind: std::env::var("BIND")
                .unwrap_or_else(|_| "127.0.0.1:3000".into())
                .parse()
                .map_err(|_| "invalid BIND")?,
            api_key: get("API_KEY")?,
            allowed_ips,
            database_url: std::env::var("DATABASE_URL")
                .unwrap_or_else(|_| "sqlite:///data/runner.db?mode=rwc".into()),
            data_dir: std::env::var("DATA_DIR")
                .unwrap_or_else(|_| "data".into())
                .into(),
            concurrency: parse_env("CONCURRENCY", 2)?,
            retention: Duration::from_secs(parse_env::<u64>("RETENTION_SECS", 604800)?),
            max_log_bytes: parse_env("MAX_LOG_BYTES", 10 * 1024 * 1024)?,
        })
    }
}
fn parse_env<T: std::str::FromStr>(key: &str, default: T) -> Result<T, String> {
    match std::env::var(key) {
        Ok(v) => v.parse().map_err(|_| format!("invalid {key}")),
        Err(_) => Ok(default),
    }
}
