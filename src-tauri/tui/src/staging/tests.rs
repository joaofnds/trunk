use std::fs;
use std::path::Path;

use git2::Repository;
use trunk_git::diff::Hunk;
use trunk_git::staging::stage_paths;
use trunk_git::status::Change;
use trunk_git::test_repo::{conflict, fixture, replace_with_a_directory, stage};
use trunk_git::users_git;

use super::{Part, Refusal, Staging};
use crate::detail::{ChangedFile, Changeset, Uncommitted, uncommitted};
use crate::diff;
use crate::fixture::commit_files;

/// Thirty numbered lines, each one in `rewritten` reading "rewritten" after its number.
fn numbered(rewritten: &[u32]) -> String {
    (1..=30)
        .map(|number| {
            if rewritten.contains(&number) {
                format!("line {number} rewritten\n")
            } else {
                format!("line {number}\n")
            }
        })
        .collect()
}

/// The hunk at `position` in the diff `changeset` shows the file `path` in.
fn shown_hunk(repo: &Repository, changeset: &Changeset, path: &str, position: usize) -> Hunk {
    diff::read(repo, changeset, &path.into())
        .unwrap()
        .hunks
        .swap_remove(position)
}

/// What the index on disk holds for the file `path`.
fn staged_text(repo: &Repository, path: &str) -> String {
    let mut index = repo.index().unwrap();
    index.read(true).unwrap();
    let entry = index.get_path(Path::new(path), 0).unwrap();

    String::from_utf8(repo.find_blob(entry.id).unwrap().content().to_vec()).unwrap()
}

fn file(path: &str, change: Change) -> ChangedFile {
    ChangedFile {
        path: path.into(),
        old_path: None,
        change,
    }
}

#[test]
fn staging_a_file_moves_its_change_to_the_staged_side() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))], "first");
    fs::write(dir.path().join("a"), "2\n").unwrap();

    Staging::Stage(Part::File("a".into())).run(&repo).unwrap();

    assert_eq!(
        uncommitted(&repo).unwrap(),
        Uncommitted {
            staged: vec![file("a", Change::Modified)],
            ..Uncommitted::default()
        }
    );
}

#[test]
fn unstaging_a_file_moves_its_change_back_to_the_unstaged_side() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))], "first");
    stage(&repo, &[("a", "2\n")]);

    Staging::Unstage(Part::File("a".into())).run(&repo).unwrap();

    assert_eq!(
        uncommitted(&repo).unwrap(),
        Uncommitted {
            unstaged: vec![file("a", Change::Modified)],
            ..Uncommitted::default()
        }
    );
}

#[test]
fn staging_a_file_with_a_conflict_is_refused_as_conflicted() {
    let (_dir, repo) = fixture();
    conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);

    let staged = Staging::Stage(Part::File("a".into())).run(&repo);

    assert_eq!(staged, Err(Refusal::Conflicted));
}

#[test]
fn staging_a_file_that_would_drop_another_path_is_refused_as_colliding() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("item", Some("1\n"))], "first");
    replace_with_a_directory(&repo, "item");

    let staged = Staging::Stage(Part::File("item/nested".into())).run(&repo);

    assert_eq!(staged, Err(Refusal::Collides));
}

#[test]
fn staging_in_a_repository_with_no_working_tree_is_refused_with_gits_reason() {
    let dir = tempfile::TempDir::new().unwrap();
    let repo = Repository::init_bare(dir.path()).unwrap();

    let staged = Staging::Stage(Part::File("a".into())).run(&repo);

    assert_eq!(
        staged,
        Err(Refusal::Git("Cannot stage in a bare repository".to_owned()))
    );
}

#[test]
fn staging_a_hunk_stages_its_lines_alone() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some(&numbered(&[])))], "first");
    fs::write(dir.path().join("a"), numbered(&[2, 29])).unwrap();
    let first = shown_hunk(&repo, &Changeset::Unstaged, "a", 0);

    Staging::Stage(Part::Hunk("a".into(), first))
        .run(&repo)
        .unwrap();

    assert_eq!(staged_text(&repo, "a"), numbered(&[2]));
}

#[test]
fn unstaging_a_hunk_unstages_its_lines_alone() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some(&numbered(&[])))], "first");
    fs::write(dir.path().join("a"), numbered(&[2, 29])).unwrap();
    stage_paths(&repo, &["a"], users_git::on_path).unwrap();
    let first = shown_hunk(&repo, &Changeset::Staged, "a", 0);

    Staging::Unstage(Part::Hunk("a".into(), first))
        .run(&repo)
        .unwrap();

    assert_eq!(staged_text(&repo, "a"), numbered(&[29]));
}

#[test]
fn staging_a_hunk_the_file_no_longer_has_is_refused_as_stale() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("hello\n"))], "first");
    fs::write(dir.path().join("a"), "changed\n").unwrap();
    let shown = shown_hunk(&repo, &Changeset::Unstaged, "a", 0);
    fs::write(dir.path().join("a"), "changed again\n").unwrap();

    let staged = Staging::Stage(Part::Hunk("a".into(), shown)).run(&repo);

    assert_eq!(staged, Err(Refusal::Stale));
}
