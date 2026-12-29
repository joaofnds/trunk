use std::path::{Path, PathBuf};

use crate::graph_input::FixtureInput;

pub(super) fn fixtures() -> Vec<(String, FixtureInput)> {
    let mut found = Vec::new();

    for entry in std::fs::read_dir(inputs_dir()).expect("read inputs dir") {
        let path = entry.expect("read input entry").path();
        let file_name = path
            .file_name()
            .expect("input has a name")
            .to_string_lossy()
            .into_owned();
        let Some(name) = file_name.strip_suffix(".json") else {
            continue;
        };

        let text = std::fs::read_to_string(&path).expect("read input");
        let input: FixtureInput = serde_json::from_str(&text)
            .unwrap_or_else(|error| panic!("parse {file_name}: {error}"));
        found.push((name.to_owned(), input));
    }

    found.sort_by(|a, b| a.0.cmp(&b.0));

    found
}

fn inputs_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("graph-corpus/inputs")
}

pub(super) fn fixture(name: &str) -> FixtureInput {
    fixtures()
        .into_iter()
        .find(|(n, _)| n == name)
        .unwrap_or_else(|| panic!("no fixture named {name}"))
        .1
}
