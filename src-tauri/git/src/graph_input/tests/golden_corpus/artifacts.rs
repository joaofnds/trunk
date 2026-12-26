use std::collections::BTreeSet;
use std::path::Path;

use super::goldens;
use crate::test_goldens::write;

pub(super) fn committed_names(dir: &Path, suffix: &str) -> BTreeSet<String> {
    std::fs::read_dir(dir)
        .expect("read artifact dir")
        .filter_map(|entry| {
            let name = entry.expect("read artifact entry").file_name();
            name.to_string_lossy()
                .strip_suffix(suffix)
                .map(str::to_owned)
        })
        .collect()
}

#[derive(Default)]
pub(super) struct Drift(pub(super) Vec<String>);

impl Drift {
    pub(super) fn check(&mut self, name: &str, artifact: &Path, rendered: &str) {
        if goldens::update_requested() {
            write(artifact, rendered);
            return;
        }

        match std::fs::read_to_string(artifact) {
            Ok(committed) if committed == rendered => {}
            Ok(_) => self.0.push(format!("{name}: changed")),
            Err(_) => self.0.push(format!("{name}: nothing committed")),
        }
    }

    pub(super) fn assert_none(self, artifact: &str) {
        let Self(drifted) = self;
        assert!(
            drifted.is_empty(),
            "{} fixture(s) drifted from their committed {artifact}:\n  {}\n\n{}",
            drifted.len(),
            drifted.join("\n  "),
            goldens::ACCEPT_HINT,
        );
    }
}
