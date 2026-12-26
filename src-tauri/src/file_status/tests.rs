mod sent_files;

use serde_json::json;

use sent_files::sent;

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
