use tempfile::TempDir;

use super::*;
use crate::reviewdb;
use crate::test_history::{TestHistory, missing_commit};

struct Fixture {
    history: TestHistory,
    store: Store,
    _data_dir: TempDir,
}

impl Fixture {
    fn new() -> Self {
        let data_dir = TempDir::new().unwrap();

        Self {
            history: TestHistory::new(),
            store: reviewdb::open(data_dir.path()).unwrap(),
            _data_dir: data_dir,
        }
    }

    fn repo_path(&self) -> &Path {
        self.history.repo.workdir().unwrap()
    }

    fn members(&self) -> Option<Vec<(git2::Oid, String)>> {
        self.store
            .read(|conn| {
                let Some(review) = reviews::active(conn, self.repo_path())? else {
                    return Ok(None);
                };

                let listed = commits::list(conn, &review)?;

                Ok(Some(
                    listed
                        .into_iter()
                        .map(|member| (member.oid.oid(), member.subject))
                        .collect(),
                ))
            })
            .unwrap()
    }
}

#[test]
fn a_commit_goes_in_under_its_subject() {
    let review = Fixture::new();

    add(
        &review.store,
        review.repo_path(),
        review.history.middle.into(),
        0,
    )
    .unwrap();

    assert_eq!(
        review.members(),
        Some(vec![(review.history.middle, "middle".to_owned())])
    );
}

#[test]
fn a_commit_the_repository_no_longer_has_goes_in_without_a_subject() {
    let review = Fixture::new();

    add(
        &review.store,
        review.repo_path(),
        missing_commit().into(),
        0,
    )
    .unwrap();

    assert_eq!(
        review.members(),
        Some(vec![(missing_commit(), String::new())])
    );
}

#[test]
fn a_range_goes_in_with_every_commits_subject() {
    let review = Fixture::new();
    let range = CommitRange {
        base: review.history.fork,
        tip: review.history.middle,
    };

    add_range(&review.store, review.repo_path(), range, 0).unwrap();

    assert_eq!(
        review.members(),
        Some(vec![
            (review.history.middle, "middle".to_owned()),
            (review.history.fork, "fork".to_owned()),
        ])
    );
}

#[test]
fn a_range_that_is_refused_starts_no_review() {
    let review = Fixture::new();
    let range = CommitRange {
        base: review.history.middle,
        tip: review.history.fork,
    };

    add_range(&review.store, review.repo_path(), range, 0).unwrap_err();

    assert_eq!(review.members(), None);
}

#[test]
fn taking_a_commit_out_with_no_active_review_starts_none() {
    let review = Fixture::new();

    remove(
        &review.store,
        review.repo_path(),
        review.history.middle.into(),
    )
    .unwrap();

    assert_eq!(review.members(), None);
}
