use serde_json::json;

pub(super) fn metadata(tag: &str) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "tag_name": tag, "draft": false, "prerelease": false, "body": "Release notes"
    }))
    .unwrap()
}
