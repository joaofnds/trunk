use crate::test_review::ReviewRepo;

pub(super) fn texts(repo: &ReviewRepo) -> Vec<String> {
    repo.threads()
        .into_iter()
        .map(|stored| stored.thread.text)
        .collect()
}
