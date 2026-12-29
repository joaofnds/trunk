use std::fs;
use std::path::Path;

use super::super::{DiscardBatch, EmptyParent};

#[test]
fn an_untracked_file_opened_after_selection_can_be_discarded_after_close() {
    let (dir, repo) = crate::test_repo::fixture();
    let path = Path::new("draft");
    let draft = dir.path().join(path);
    fs::write(&draft, "shown").unwrap();
    let inspect = || DiscardBatch::inspect(&repo, [path]).unwrap();
    let mut first = inspect();
    let reader = fs::File::open(&draft).unwrap();

    assert!(first.remove_untracked(path, EmptyParent::Keep).is_err());
    assert_eq!(fs::read(&draft).unwrap(), b"shown");
    drop(reader);
    inspect().remove_untracked(path, EmptyParent::Keep).unwrap();
    assert!(!draft.exists());
}
