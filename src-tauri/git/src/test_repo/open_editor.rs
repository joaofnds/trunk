use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::Path;

/// An editor that keeps the file open between saves, and adds `saved again` to it on the
/// next one.
pub(crate) struct OpenEditor(File);

impl OpenEditor {
    pub(crate) fn on(file: &Path) -> Self {
        Self(OpenOptions::new().append(true).open(file).unwrap())
    }

    pub(crate) fn save_again(mut self) {
        self.0.write_all(b"saved again\n").unwrap();
    }
}
