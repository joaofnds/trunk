use std::path::{Path, PathBuf};

use crate::graph_layout::GraphResult;

/// One fixture's layout, plus the `wipCount`
/// `RepoView` derives alongside it. The TypeScript render goldens mount the
/// graph column against these, so their inputs are placements the backend
/// really produces rather than hand-authored shapes. Graph IPC adds a revision
/// envelope; that publication identity is not part of a layout golden.
#[derive(serde::Serialize)]
struct LayoutExport<'a> {
    #[serde(rename = "wipCount")]
    wip_count: usize,
    layout: &'a GraphResult,
}

pub(super) fn render(result: &GraphResult, wip_count: usize) -> String {
    let export = LayoutExport {
        wip_count,
        layout: result,
    };

    let mut json = serde_json::to_string_pretty(&export).expect("serialize layout export");
    json.push('\n');

    json
}

pub(super) fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("graph-corpus/goldens/exports")
}

pub(super) fn path(name: &str) -> PathBuf {
    dir().join(format!("{name}.json"))
}
