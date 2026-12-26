use git2::Oid;
use trunk_git::error::Code;

use crate::range::CommitRange;
use crate::test_history::TestHistory;

pub(super) fn commits(history: &TestHistory, base: Oid, tip: Oid) -> Vec<Oid> {
    CommitRange { base, tip }.commits(&history.repo).unwrap()
}

pub(super) fn refusal(history: &TestHistory, base: Oid, tip: Oid) -> Code {
    CommitRange { base, tip }
        .commits(&history.repo)
        .unwrap_err()
        .code
}
