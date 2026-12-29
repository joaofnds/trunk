mod cache;

use trunk_git::git_path::ShownOldPath;
use trunk_git::object_id::ObjectId;

use super::highlighting::{MAX_SYNTAX_PARSE_LINES, enrich_file_diff};
use super::side_content::SideContent;
use super::{DiffHunk, DiffLine, FileDiff};
use crate::syntax;
use crate::word_spans::LinePairing;
use trunk_git::diff::Origin;

pub(crate) use cache::CurrentSourceCache;

/// `None` where the file cannot be cleaned as git does. A view with no id still shows
/// the file and only skips the comparison with the version the credit reads.
fn working_tree_id(repo: &git2::Repository, file_path: &str, bytes: &[u8]) -> Option<ObjectId> {
    let text = trunk_git::working_text::cleaned(repo, file_path, bytes)
        .ok()?
        .ok()?;
    git2::Oid::hash_object(git2::ObjectType::Blob, &text)
        .ok()
        .map(ObjectId::from)
}

fn binary_current_file_diff(file_path: &str, size: u64) -> FileDiff {
    FileDiff {
        path: file_path.into(),
        old_path: ShownOldPath::default(),
        status: None,
        untracked: false,
        is_binary: true,
        old_mode: None,
        new_mode: None,
        old_size: None,
        new_size: Some(size),
        old_id: None,
        new_id: None,
        hidden_whitespace_changes: 0,
        hunks: vec![],
    }
}

/// Both sides carry `id`, since the view shows the one version on both.
pub(super) fn build_current_file_diff(
    file_path: &str,
    bytes: Vec<u8>,
    id: Option<ObjectId>,
) -> FileDiff {
    let hunk = whole_file_hunk(&String::from_utf8_lossy(&bytes));
    let can_highlight = hunk.new_lines <= MAX_SYNTAX_PARSE_LINES
        && syntax::FileName::of(file_path).has_highlighter();
    let mut file = FileDiff {
        path: file_path.into(),
        old_path: ShownOldPath::default(),
        status: None,
        untracked: false,
        is_binary: false,
        old_mode: None,
        new_mode: None,
        old_size: None,
        new_size: None,
        old_id: id,
        new_id: id,
        hidden_whitespace_changes: 0,
        hunks: if hunk.lines.is_empty() {
            vec![]
        } else {
            vec![hunk]
        },
    };
    if can_highlight {
        let side = SideContent {
            old: None,
            new: Some(bytes),
        };
        enrich_file_diff(&mut file, &side);
    }

    file
}

fn whole_file_hunk(text: &str) -> DiffHunk {
    let lines: Vec<DiffLine> = (1..)
        .zip(text.split_inclusive('\n'))
        .map(|(number, content)| DiffLine {
            origin: Origin::Context,
            content: content.to_string(),
            old_lineno: Some(number),
            new_lineno: Some(number),
            spans: vec![],
            pairing: LinePairing::Unknown,
        })
        .collect();
    let count = u32::try_from(lines.len()).unwrap_or(u32::MAX);

    DiffHunk {
        header: format!("@@ -1,{count} +1,{count} @@"),
        old_start: 1,
        old_lines: count,
        new_start: 1,
        new_lines: count,
        fingerprint: None,
        lines,
    }
}

#[cfg(test)]
mod tests;
