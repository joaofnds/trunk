use trunk_git::test_repo::{TestRepository, delete_loose_object};

use super::*;

#[test]
fn an_unregistered_path_is_not_open() {
    let open = OpenRepos::default();

    let err = open.path_for(&"/not/a/registered/repo".into()).unwrap_err();

    assert_eq!(err.code, Code::NotOpen);
}

#[test]
fn the_not_open_message_names_the_repository_not_its_location() {
    let open = OpenRepos::default();

    let err = open
        .path_for(&"/home/someone/code/trunk".into())
        .unwrap_err();

    assert_eq!(err.message, "Repository not open: trunk");
}

#[test]
fn a_key_with_no_final_component_names_itself() {
    let open = OpenRepos::default();

    let err = open.path_for(&"/".into()).unwrap_err();

    assert_eq!(err.message, "Repository not open: /");
}

#[test]
fn a_registered_path_resolves_to_its_location_on_disk() {
    let open = OpenRepos::from_iter([("key".into(), PathBuf::from("/on/disk"))]);

    assert_eq!(open.path_for(&"key".into()).unwrap(), Path::new("/on/disk"));
}

#[test]
fn a_branch_that_has_not_moved_keeps_its_counts_between_listings() {
    let repository = TestRepository::builder()
        .with_file("a", "1")
        .with_commit("published")
        .with_remote("origin")
        .with_pushed("origin", "main")
        .with_tracking("origin", "main")
        .with_file("a", "2")
        .with_commit("local")
        .with_file("a", "3")
        .with_commit("local again")
        .build();
    let key = RepoPath::from("key");
    let open = OpenRepos::from_iter([(key.clone(), repository.repo_path().to_owned())]);
    open.list_refs(&key).unwrap();
    delete_loose_object(&repository.repo(), repository.id_of("main~1").oid());

    let main = open.list_refs(&key).unwrap().local.remove(0);

    assert_eq!((main.ahead, main.behind), (2, 0));
}

#[cfg(unix)]
#[test]
fn a_repository_opened_through_a_link_is_located_in_the_folder_it_leads_to() {
    let repository = TestRepository::new_empty();
    let link = repository.worktrees_dir().join("link");
    std::os::unix::fs::symlink(repository.repo_path(), &link).unwrap();
    let open = OpenRepos::from_iter([("key".into(), link)]);

    let locations = open.canonical_locations();

    assert_eq!(locations, [repository.repo_path().canonicalize().unwrap()]);
}
