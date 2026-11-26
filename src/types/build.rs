use crate::ApiError;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
#[derive(Deserialize, Serialize, Clone)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Build {
    Podman {
        image: String,
        run_command: String,
        #[serde(default)]
        env: HashMap<String, String>,
    },
}
impl Build {
    pub(crate) fn validate(&self) -> Result<(), ApiError> {
        let Self::Podman {
            image,
            run_command,
            env,
        } = self;
        if image.is_empty() || run_command.is_empty() {
            return Err(ApiError::BadRequest(
                "build.image and build.run_command are required".into(),
            ));
        }
        if env.keys().any(|k| {
            k.is_empty()
                || k.contains('=')
                || !k.bytes().all(|c| c == b'_' || c.is_ascii_alphanumeric())
        }) {
            return Err(ApiError::BadRequest(
                "invalid environment variable name".into(),
            ));
        }
        Ok(())
    }
    pub(crate) fn image(&self) -> &str {
        let Self::Podman { image, .. } = self;
        image
    }
}
