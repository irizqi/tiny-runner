mod api;
mod artifact;
mod config;
mod error;
mod runner;
mod state;
mod store;
pub mod types;

pub(crate) mod anyhowless {
    #[derive(Debug)]
    pub struct Error(pub String);
    impl std::fmt::Display for Error {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str(&self.0)
        }
    }
    impl std::error::Error for Error {}
    impl From<sqlx::Error> for Error {
        fn from(v: sqlx::Error) -> Self {
            Self(v.to_string())
        }
    }
    impl From<std::io::Error> for Error {
        fn from(v: std::io::Error) -> Self {
            Self(v.to_string())
        }
    }
    impl From<serde_json::Error> for Error {
        fn from(v: serde_json::Error) -> Self {
            Self(v.to_string())
        }
    }
}

pub use api::build;
pub use config::Config;
pub use error::ApiError;
pub use runner::retention_loop;
pub use state::AppState;
pub use types::{Build, NewJob, Source, Target};
