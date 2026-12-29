use std::io::Write;

use trunk_git::error::TrunkError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
}

impl Format {
    #[must_use]
    pub(crate) const fn asked(json: bool) -> Self {
        if json { Self::Json } else { Self::Text }
    }
}

pub(super) fn print(out: &mut dyn Write, text: &str) -> Result<(), TrunkError> {
    out.write_all(text.as_bytes())?;
    out.flush()?;

    Ok(())
}
