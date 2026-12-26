use crate::git_path::GitPath;

pub(super) fn sent(json: &str) -> GitPath {
    serde_json::from_str(json).unwrap()
}
