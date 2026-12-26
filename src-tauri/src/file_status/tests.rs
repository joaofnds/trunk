use serde_json::json;

use super::*;

fn sent(path: &[u8], old_path: Option<&[u8]>) -> serde_json::Value {
    let file = ChangedFile {
        path: path.into(),
        old_path: old_path.map(GitPath::from),
        change: Change::Renamed,
    };

    serde_json::to_value(FileStatus::from(file)).unwrap()
}

#[test]
fn a_file_that_did_not_move_is_sent_with_no_old_path() {
    assert_eq!(
        sent(b"new.txt", None),
        json!({ "path": "new.txt", "old_path": null, "status": "Renamed" })
    );
}

#[test]
fn paths_that_are_not_utf_8_are_sent_escaped_beside_their_bytes() {
    assert_eq!(
        sent(b"n\xff", Some(b"o\xff")),
        json!({
            "path": "n\\xff",
            "path_bytes": [110, 255],
            "old_path": "o\\xff",
            "old_path_bytes": [111, 255],
            "status": "Renamed",
        })
    );
}
