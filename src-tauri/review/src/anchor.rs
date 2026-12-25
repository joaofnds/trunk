//! The lines of a commit's file a comment is left on.

use serde::{Deserialize, Serialize};
use trunk_git::commit_id::CommitId;
use ts_rs::TS;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq, TS)]
pub enum Source {
    Diff,
    FullFile,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq, TS)]
pub enum Side {
    Old,
    New,
}

#[derive(Debug, Serialize, Deserialize, Clone, TS)]
pub struct Anchor {
    pub commit_oid: CommitId,
    #[serde(flatten)]
    pub lines: FileLines,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq, TS)]
pub struct FileLines {
    pub file_path: String,
    pub source: Source,
    pub side: Side,
    pub start_line: u32,
    pub end_line: u32,
}
