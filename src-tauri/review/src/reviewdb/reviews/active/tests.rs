use tempfile::TempDir;

use super::*;

#[test]
fn a_new_review_takes_the_place_of_the_active_one() {
    let dir = TempDir::new().unwrap();
    let store = crate::reviewdb::open(dir.path()).unwrap();
    let repo = Path::new("/repo");
    store.write(|tx| ensure_active(tx, repo, 0)).unwrap();

    let created = store.write(|tx| create_active(tx, repo, 1)).unwrap();

    assert_eq!(
        store.read(|conn| active(conn, repo)).unwrap(),
        Some(created)
    );
}
