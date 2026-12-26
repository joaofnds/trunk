use crate::history::blame::runs::{BlameCommit, BlameRun, Credit};

pub(super) fn commit(name: &str, summary: &str) -> BlameCommit {
    BlameCommit {
        summary: summary.to_owned(),
        author_name: name.to_owned(),
        author_email: format!("{name}@example.invalid"),
        author_timestamp: 1_700_000_000,
        committer_name: "Ci".to_owned(),
        committer_email: "ci@example.invalid".to_owned(),
        committer_timestamp: 1_700_000_100,
        boundary: false,
    }
}

pub(super) fn run(line: u32, count: u32, oid: &str, source_line: u32) -> BlameRun {
    BlameRun {
        line,
        count,
        commit: oid.parse().unwrap(),
        source_path: "retry.ts".into(),
        source_line,
        credit: Credit::Changed,
        before: None,
    }
}
