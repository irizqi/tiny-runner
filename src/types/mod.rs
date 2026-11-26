mod build;
mod source;
mod target;

pub use build::Build;
pub use source::Source;
pub use target::Target;

use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Clone)]
pub struct NewJob {
    pub source: Source,
    pub build: Build,
    pub target: Target,
}
