use std::fs;

use super::beside_a_session_file_from_before_the_store::{FILE, SESSION};
use crate::test_review::ReviewRepo;

pub(super) fn repo_with_a_session() -> ReviewRepo {
    let repo = ReviewRepo::new();
    let file = repo.context.data_dir().join(FILE);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, SESSION).unwrap();

    repo.reopened()
}
