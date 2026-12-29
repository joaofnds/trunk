//! The captured inputs the named-rule placement tests read, in place of building a repository.
//!
//! One file per repository shape, written by `just graph-capture` through `fidelity.rs`. The data is `graph::capture`'s own output, so a test reading
//! it asserts against what the repository really produces; `just graph-fidelity` is what keeps
//! that true. Deliberately outside `graph-corpus/inputs/`, which the golden corpus tests demand a
//! golden and an export for.

use std::path::{Path, PathBuf};

use crate::graph_input::{self, FixtureInput};
use crate::graph_layout::{GraphCommit, GraphResult};

pub(super) fn path(name: &str) -> PathBuf {
    dir().join(format!("{name}.json"))
}

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("graph-corpus/rule-inputs")
}

/// The layout for `name`, from the same lane assignment and hydration a `GraphSnapshot` runs,
/// but not through `graph::snapshot`: this skips `capture`/`apply_visibility` and lays out
/// the fixture's own capture directly, by design (see "Two kinds of test" in
/// `.claude/rules/commit-graph.md`).
pub(super) fn walk(name: &str, offset: usize, limit: usize) -> GraphResult {
    graph_input::layout(&read(name).capture.to_source(), offset, limit)
}

fn read(name: &str) -> FixtureInput {
    let file = path(name);
    let text = std::fs::read_to_string(&file).unwrap_or_else(|error| {
        panic!(
            "read {}: {error}, which `just graph-capture` writes",
            file.display()
        )
    });

    serde_json::from_str(&text).unwrap_or_else(|error| panic!("parse {}: {error}", file.display()))
}

pub(super) fn commits(name: &str) -> Vec<GraphCommit> {
    walk(name, 0, usize::MAX).commits
}
