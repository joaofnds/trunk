use super::*;
use serde_json::json;

#[test]
fn feed_rejects_a_changed_baseline_prerelease_oversize_and_cross_release_url() {
    let valid = json!({"version":"2.0.0","platforms":{"darwin-aarch64":{
        "url":"https://github.com/joaofnds/trunk/releases/download/v2.0.0/Trunk.app.tar.gz",
        "signature":"unused", "minimumOsVersion":"13.0", "size":4,
        "sha256":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"
    }}});
    assert!(artifact(&valid, "darwin-aarch64", "13.0").is_ok());
    for (path, value) in [
        ("/version", json!("2.0.0-beta.1")),
        ("/platforms/darwin-aarch64/minimumOsVersion", json!("14.0")),
        (
            "/platforms/darwin-aarch64/size",
            json!(MAX_ARTIFACT_BYTES + 1),
        ),
        (
            "/platforms/darwin-aarch64/url",
            json!("https://github.com/joaofnds/trunk/releases/download/v1.0.0/Trunk.app.tar.gz"),
        ),
    ] {
        let mut invalid = valid.clone();
        *invalid.pointer_mut(path).unwrap() = value;
        assert!(artifact(&invalid, "darwin-aarch64", "13.0").is_err());
    }
}
