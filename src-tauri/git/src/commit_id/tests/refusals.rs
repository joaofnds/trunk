use crate::commit_id::CommitId;
use crate::error::Code;

pub(super) fn refusal_of(written: &str) -> Code {
    written.parse::<CommitId>().unwrap_err().code
}
