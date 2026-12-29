use tempfile::TempDir;

use crate::reviewdb::Store;
use crate::reviewdb::statements::Statements;

pub(super) fn store_with_reviews(ids: &[&str]) -> (TempDir, Store) {
    let dir = TempDir::new().unwrap();
    let store = crate::reviewdb::open(dir.path()).unwrap();
    store
        .write(|transaction| {
            for id in ids {
                transaction.run(
                    "INSERT INTO reviews (id, repo_path, title, created_at, updated_at)
                         VALUES (?1, '/repo', 't', 0, 0)",
                    [id],
                )?;
            }
            Ok(())
        })
        .unwrap();

    (dir, store)
}
