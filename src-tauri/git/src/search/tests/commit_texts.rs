use crate::commit_id::CommitId;
use crate::graph_layout::{RefLabel, RefType};
use crate::search::CommitText;

pub(super) fn sha() -> CommitId {
    format!("9f3a0c1d{}", "0".repeat(32)).parse().unwrap()
}

pub(super) fn commit<'a>(summary: &'a str, refs: &'a [RefLabel]) -> CommitText<'a> {
    CommitText {
        oid: sha(),
        summary,
        body: None,
        author_name: "Ada Lovelace",
        refs,
    }
}

pub(super) fn branch(short_name: &str) -> RefLabel {
    RefLabel {
        name: format!("refs/heads/{short_name}"),
        short_name: short_name.to_owned(),
        ref_type: RefType::LocalBranch,
        is_head: false,
        color_index: 0,
    }
}
