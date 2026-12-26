use std::cell::Cell;
use std::fs::File;
use std::path::Path;

use git2::{Index, Repository};

use super::change_index;
use crate::error::TrunkError;
use crate::test_repo::{commit_files, fixture, stage};

fn stage_in_the_same_tick(repo: &Repository, files: &[(&str, &str)]) {
    let index = repo.path().join("index");
    let replaced = index.metadata().unwrap();

    stage(repo, files);

    let written = File::options().write(true).open(&index).unwrap();
    written.set_modified(replaced.modified().unwrap()).unwrap();
    assert_eq!(written.metadata().unwrap().len(), replaced.len());
}

fn put(repo: &Repository, index: &mut Index, name: &str, text: &str) -> Result<(), TrunkError> {
    let mut entry = index.get_path(Path::new(name), 0).unwrap();
    entry.id = repo.blob(text.as_bytes())?;

    Ok(index.add(&entry)?)
}

fn staged(repo: &Repository, name: &str) -> String {
    let index = Repository::open(repo.path()).unwrap().index().unwrap();
    let entry = index.get_path(Path::new(name), 0).unwrap();

    String::from_utf8(repo.find_blob(entry.id).unwrap().content().to_vec()).unwrap()
}

#[test]
fn keeps_what_another_git_stages_meanwhile_at_the_same_size_and_time() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a.txt", Some("one\n")), ("b.txt", Some("one\n"))]);
    stage(&repo, &[("a.txt", "two\n")]);
    let other_git = Repository::open(repo.path()).unwrap();
    let other_git_ran = Cell::new(false);

    change_index(&repo, |index| {
        if !other_git_ran.replace(true) {
            stage_in_the_same_tick(&other_git, &[("a.txt", "six\n")]);
        }
        put(&repo, index, "b.txt", "two\n")
    })
    .unwrap();

    assert_eq!(
        [staged(&repo, "a.txt"), staged(&repo, "b.txt")],
        ["six\n", "two\n"]
    );
}
