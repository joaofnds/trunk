use trunk_git::error::TrunkError;

use crate::reviewdb::visible::Candidates;

pub(super) fn resolve(candidates: &[&str], raw: &str) -> Result<String, TrunkError> {
    Candidates {
        noun: "review",
        all: candidates.iter().map(|id| (*id).to_owned()).collect(),
        id_of: |id: &String| id.as_str(),
    }
    .named(raw)
}
