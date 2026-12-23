//! What a change made elsewhere brings on screen.

use std::path::{Path, PathBuf};

use git2::Repository;
use trunk_git::status::Change;

use crate::app::Row;
use crate::detail::Detail;
use crate::journeys::session::Session;
use crate::journeys::two_files::{lines_with, two_files_changed};

#[test]
fn a_file_edited_in_a_clean_worktree_brings_the_wip_row() {
    let mut session = Session::open(two_files_changed(), 150, 30);

    session.write("b.txt", "beta\ngamma\ndelta\n");
    session.refresh();

    assert!(
        matches!(session.app.graph.row_at(0), Row::Wip),
        "{}",
        session.dump()
    );
}

#[test]
fn a_commit_made_elsewhere_shows_at_the_top_of_the_graph() {
    let mut session = Session::open(two_files_changed(), 150, 30);

    session.commit(&[("c.txt", Some("new\n"))], "third: add c");
    session.refresh();

    assert!(session.shows("third: add c"), "{}", session.dump());
}

#[test]
fn the_open_diff_shows_the_files_new_contents_with_its_cursor_and_scroll_kept() {
    let mut session = Session::open(two_files_changed(), 150, 12);
    session.write(
        "a.txt",
        &lines_with(&[(2, "EDITED TWO"), (20, "EDITED TWENTY")]),
    );
    session.refresh();
    session.press("k<enter><enter>}j");
    let place = (session.app.diff.row(), session.app.diff.offset);

    session.write(
        "a.txt",
        &lines_with(&[(2, "EDITED TWO"), (20, "EDITED AGAIN")]),
    );
    session.refresh();

    assert!(
        session.shows("EDITED AGAIN") && (session.app.diff.row(), session.app.diff.offset) == place,
        "{place:?}\n{}",
        session.dump()
    );
}

#[test]
fn a_deepened_shallow_clone_shows_the_parent_its_boundary_commit_gained() {
    let dir = two_files_changed();
    let shallow = make_shallow_at_head(dir.path());
    let mut session = Session::open(dir, 150, 30);

    std::fs::remove_file(shallow).unwrap();
    session.refresh();

    assert!(
        matches!(
            session.app.detail.read(),
            Some(Ok(Detail::Commit(_, changes)))
                if !changes.files.is_empty()
                    && changes.files.iter().all(|file| file.change == Change::Modified)
        ),
        "{:?}",
        session.app.detail.read()
    );
}

/// Makes the repository at `workdir` a shallow clone whose history begins at HEAD, as
/// `git clone --depth 1` does, and returns the file that records it.
fn make_shallow_at_head(workdir: &Path) -> PathBuf {
    let repo = Repository::open(workdir).unwrap();
    let head = repo.head().unwrap().target().unwrap();
    let shallow = repo.path().join("shallow");
    std::fs::write(&shallow, format!("{head}\n")).unwrap();

    shallow
}
