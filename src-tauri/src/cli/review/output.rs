//! How a verb answers: as text or JSON, written to its caller's sink.

use std::io::Write;
use trunk_git::error::{Code, TrunkError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
}

impl Format {
    /// What `--json`, given or not, asks for.
    #[must_use]
    pub const fn asked(json: bool) -> Self {
        if json { Self::Json } else { Self::Text }
    }
}

pub(super) fn print(out: &mut dyn Write, text: &str) -> Result<(), TrunkError> {
    out.write_all(text.as_bytes())
        .and_then(|()| out.flush())
        .map_err(|e| TrunkError::new(Code::Io, e.to_string()))
}
