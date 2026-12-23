use super::super::{MergeRegion, Side};

pub(super) const MARKER_SIZE: usize = 7;

pub(super) fn lines(text: &str) -> Vec<String> {
    text.split('\n').map(str::to_owned).collect()
}

pub(super) fn merged_output(regions: &[MergeRegion]) -> String {
    let lines: Vec<&str> = regions
        .iter()
        .flat_map(|region| match region {
            MergeRegion::Merged { merged_lines, .. } => merged_lines.as_slice(),
            MergeRegion::Conflict { .. } => &[],
        })
        .map(String::as_str)
        .collect();

    lines.join("\n")
}

/// A side's pane: its own lines beside what git merged, and its lines of each conflict.
pub(super) fn pane(regions: &[MergeRegion], side: Side) -> String {
    let lines: Vec<&str> = regions
        .iter()
        .flat_map(|region| match side {
            Side::Ours => region.ours(),
            Side::Theirs => region.theirs(),
        })
        .map(String::as_str)
        .collect();

    lines.join("\n")
}

/// The file with every conflict resolved to `side`.
pub(super) fn taking(regions: &[MergeRegion], side: Side) -> String {
    let lines: Vec<&str> = regions
        .iter()
        .flat_map(|region| match (region, side) {
            (MergeRegion::Merged { merged_lines, .. }, _) => merged_lines.as_slice(),
            (MergeRegion::Conflict { ours_lines, .. }, Side::Ours) => ours_lines.as_slice(),
            (MergeRegion::Conflict { theirs_lines, .. }, Side::Theirs) => theirs_lines.as_slice(),
        })
        .map(String::as_str)
        .collect();

    lines.join("\n")
}

pub(super) fn conflicts(regions: &[MergeRegion]) -> Vec<(Vec<String>, Vec<String>)> {
    regions
        .iter()
        .filter_map(|region| match region {
            MergeRegion::Conflict {
                ours_lines,
                theirs_lines,
            } => Some((ours_lines.clone(), theirs_lines.clone())),
            MergeRegion::Merged { .. } => None,
        })
        .collect()
}
