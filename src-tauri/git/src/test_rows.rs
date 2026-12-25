//! A graph row for the tests that give one only the fields they are about.

use crate::commit_id::CommitId;
use crate::types::GraphCommit;

/// The row of `oid`, in the first lane, with no text, no parents and no refs.
#[must_use]
pub fn blank_row(oid: CommitId) -> GraphCommit {
    GraphCommit {
        oid,
        short_oid: oid.short(),
        summary: String::new(),
        body: None,
        author_name: String::new(),
        author_email: String::new(),
        author_timestamp: 0,
        parent_oids: Vec::new(),
        column: 0,
        color_index: 0,
        edges: Vec::new(),
        refs: Vec::new(),
        is_head: false,
        is_merge: false,
        is_branch_tip: false,
        is_stash: false,
        in_head_chain: false,
        lane_ref: None,
    }
}
