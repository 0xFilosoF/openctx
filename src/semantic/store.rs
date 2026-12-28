//! No asset access on default builds or hosts outside the pinned runtime profile.

use super::*;

pub(crate) struct Store;

fn disabled() -> Error {
    if cfg!(feature = "semantic") {
        unavailable(
            "unsupported_platform",
            "The pinned E5 profile requires Linux x86-64 glibc. Use lexical retrieval on this host.",
        )
    } else {
        unavailable(
            "feature_disabled",
            "Install openctx with --features semantic and run openctx index build --model-dir /absolute/path/to/local-model.",
        )
    }
}

impl Store {
    pub fn new(_: PathBuf) -> Self {
        Self
    }

    pub fn build(&self, _: &Index, _: &Path) -> Result<Value> {
        Err(disabled())
    }
}

impl Provider for Store {
    fn discover(&self, _: &Index, _: &str, _: &[bool]) -> Result<Vec<(usize, Support)>> {
        Err(disabled())
    }
}
