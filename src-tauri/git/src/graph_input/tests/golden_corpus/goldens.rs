use std::path::{Path, PathBuf};

use crate::test_goldens::is_asked_through;

/// Set by `just graph-accept`, never by an ordinary test recipe. A golden that
/// regenerates as a side effect of running the suite pins nothing.
const UPDATE_VAR: &str = "TRUNK_ACCEPT_GRAPH_GOLDENS";

pub(super) const ACCEPT_HINT: &str = "A red graph golden is a suspected defect, not a stale artifact. \
Investigate first. If the new layout is genuinely intended, accept it with \
`just graph-accept \"<reason>\"`, which records the reason in docs/commit-graph-changelog.md. \
Never set TRUNK_ACCEPT_GRAPH_GOLDENS by hand, and accept only at the user's explicit direction.";

pub(super) fn update_requested() -> bool {
    is_asked_through(UPDATE_VAR)
}

pub(super) fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("graph-corpus/goldens/graph")
}

pub(super) fn path(name: &str) -> PathBuf {
    dir().join(format!("{name}.txt"))
}
