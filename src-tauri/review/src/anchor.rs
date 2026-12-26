use serde::{Deserialize, Serialize};
use trunk_git::commit_id::CommitId;
use ts_rs::TS;

use crate::comment_lines::CommentLines;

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

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq, TS)]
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
    #[serde(flatten)]
    pub span: CommentLines,
}
