use super::{Store, sqlite_error};

pub(super) fn count_reviews(store: &Store) -> i64 {
    store
        .read(|connection| {
            connection
                .query_row("SELECT COUNT(*) FROM reviews", [], |row| row.get(0))
                .map_err(sqlite_error)
        })
        .unwrap()
}

pub(super) fn insert_review(store: &Store, id: &str) {
    store
        .write(|transaction| {
            transaction
                .execute(
                    "INSERT INTO reviews (id, repo_path, title, created_at, updated_at)
                     VALUES (?1, '/repo', 'title', 0, 0)",
                    [id],
                )
                .map_err(sqlite_error)?;
            Ok(())
        })
        .unwrap();
}
