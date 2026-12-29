mod entries;

use git2::{ObjectType, Repository};

use super::*;
use crate::test_repo::delete_loose_object;
use entries::{kind_at, with_a_guide};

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
