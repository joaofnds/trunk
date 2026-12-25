use super::*;
use crate::test_repo::{commit_files, delete_loose_object, fixture};
use git2::{ObjectType, Repository};
use tempfile::TempDir;

fn with_a_guide() -> (TempDir, Repository) {
    let (dir, repo) = fixture();
    std::fs::create_dir(dir.path().join("docs")).unwrap();
    commit_files(&repo, &[("docs/guide.md", Some("text"))]);

    (dir, repo)
}

fn kind_at(repo: &Repository, path: &str) -> Result<Option<ObjectType>, ErrorCode> {
    let tree = repo.head().unwrap().peel_to_tree().unwrap();

    at(&tree, Path::new(path))
        .map(|entry| entry.map(|entry| entry.kind().unwrap()))
        .map_err(|error| error.code())
}

#[test]
fn finds_a_file_in_a_folder() {
    let (_dir, repo) = with_a_guide();

    assert_eq!(kind_at(&repo, "docs/guide.md"), Ok(Some(ObjectType::Blob)));
}

#[test]
fn finds_nothing_where_the_folder_has_no_such_file() {
    let (_dir, repo) = with_a_guide();

    assert_eq!(kind_at(&repo, "docs/gone.md"), Ok(None));
}

#[test]
fn finds_nothing_in_a_folder_the_tree_lacks() {
    let (_dir, repo) = with_a_guide();

    assert_eq!(kind_at(&repo, "gone/guide.md"), Ok(None));
}

#[test]
fn finds_nothing_below_a_file() {
    let (_dir, repo) = with_a_guide();

    assert_eq!(kind_at(&repo, "docs/guide.md/part"), Ok(None));
}

#[test]
fn reports_a_folder_the_repository_does_not_hold() {
    let (dir, repo) = with_a_guide();
    let tree = repo.head().unwrap().peel_to_tree().unwrap();
    delete_loose_object(&repo, tree.get_name("docs").unwrap().id());
    let reopened = Repository::open(dir.path()).unwrap();

    assert_eq!(
        kind_at(&reopened, "docs/guide.md"),
        Err(ErrorCode::GenericError)
    );
}
