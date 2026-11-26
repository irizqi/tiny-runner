use crate::ApiError;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Clone)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Source {
    Git {
        url: String,
        #[serde(default)]
        access_token: Option<String>,
        #[serde(default, rename = "ref")]
        git_ref: Option<String>,
    },
}
impl Source {
    pub(crate) fn validate(&self) -> Result<(), ApiError> {
        let Self::Git { url, .. } = self;
        if url.is_empty() {
            return Err(ApiError::BadRequest("source.url is required".into()));
        }
        if !url.starts_with("https://") {
            return Err(ApiError::BadRequest("source.url must use https://".into()));
        }
        Ok(())
    }
    pub(crate) fn url(&self) -> &str {
        let Self::Git { url, .. } = self;
        url
    }
}
