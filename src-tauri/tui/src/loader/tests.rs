use std::fs;

use git2::Repository;
use tempfile::TempDir;

use super::open;
use crate::app::{Action, Row};
use crate::detail::{Detail, Selection};
use crate::diff::text;

#[test]
fn a_new_repository_with_an_uncommitted_file_opens_on_its_wip_row() {
    let dir = TempDir::new().unwrap();
    Repository::init(dir.path()).unwrap();
    fs::write(dir.path().join("notes.txt"), "draft").unwrap();

    let (app, _) = open(dir.path()).unwrap();

    assert_eq!(app.graph.row_count(), 1);
    assert!(matches!(app.graph.row_at(0), Row::Wip));
}

#[test]
fn the_selected_rows_detail_is_read_from_the_repository() {
    let dir = TempDir::new().unwrap();
    Repository::init(dir.path()).unwrap();
    fs::write(dir.path().join("notes.txt"), "draft\n").unwrap();
    let (mut app, repo) = open(dir.path()).unwrap();

    repo.show_wanted(&mut app);

    assert!(
        matches!(app.detail.read(), Some(Ok(Detail::Uncommitted(uncommitted))) if uncommitted.unstaged.len() == 1),
        "{:?}",
        app.detail.read()
    );
    assert_eq!(app.detail_wanted(), None::<Selection>);
}

#[test]
fn an_opened_files_diff_is_read_from_the_repository() {
    let dir = TempDir::new().unwrap();
    Repository::init(dir.path()).unwrap();
    fs::write(dir.path().join("notes.txt"), "draft\n").unwrap();
    let (mut app, repo) = open(dir.path()).unwrap();
    repo.show_wanted(&mut app);
    app.apply(Action::NextPane, 10);
    app.apply(Action::Open, 10);

    repo.show_wanted(&mut app);

    assert!(
        matches!(app.diff.read(), Some(Ok(diff)) if text(&diff.hunks[0].lines[0].content) == "draft"),
        "{:?}",
        app.diff.read()
    );
}
