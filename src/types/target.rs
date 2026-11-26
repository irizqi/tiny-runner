use crate::{artifact::safe_relative, ApiError};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
#[derive(Deserialize, Serialize, Clone)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Target {
    Dir {
        output: PathBuf,
        #[serde(default)]
        artifact_paths: Vec<String>,
    },
}
impl Target {
    pub(crate) fn validate(&self) -> Result<(), ApiError> {
        let Self::Dir {
            output,
            artifact_paths,
        } = self;
        if !output.is_absolute() {
            return Err(ApiError::BadRequest(
                "target.output must be an absolute path".into(),
            ));
        }
        if artifact_paths.iter().any(|p| !safe_relative(p)) {
            return Err(ApiError::BadRequest(
                "target.artifact_paths must be relative without '..'".into(),
            ));
        }
        Ok(())
    }
}
