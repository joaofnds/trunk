use trunk_git::diff::Origin;
use trunk_git::error::{Code, TrunkError};
use trunk_git::refs::{Head, LocalBranch, Refs, RemoteTrackingBranch, Tag};
use trunk_git::status::Change;
use trunk_git::types::GraphCommit;

use crate::app::{Action, App, Entry};
use crate::detail::{ChangedFile, Changes, Changeset, Detail, Selection, Uncommitted};
use crate::diff::FileDiff;
use crate::fixture::{blank_commit, diff_line, hunk, oid};

pub fn unread() -> TrunkError {
    TrunkError::new(Code::NotFound, "unread")
}

pub fn commit(oid: &str, parents: &[&str]) -> GraphCommit {
    GraphCommit {
        oid: oid.to_owned(),
        short_oid: oid.to_owned(),
        summary: format!("commit {oid}"),
        body: None,
        author_name: "Ada Lovelace".to_owned(),
        author_email: String::new(),
        author_timestamp: 1,
        parent_oids: parents.iter().map(|&p| p.to_owned()).collect(),
        column: 0,
        color_index: 0,
        edges: Vec::new(),
        refs: Vec::new(),
        is_head: false,
        is_merge: false,
        is_branch_tip: false,
        is_stash: false,
        in_head_chain: true,
        lane_ref: None,
    }
}

pub fn app() -> App {
    let (refs, commits) = main_at_c();

    App::new("repo".to_owned(), &refs, commits, false)
}

/// [`app`] with uncommitted changes in its worktree, so the WIP row above `c` is
/// selected.
pub fn wip_app() -> App {
    let (refs, commits) = main_at_c();

    App::new("repo".to_owned(), &refs, commits, true)
}

pub fn local(name: &str, is_head: bool, tip: Option<&str>) -> LocalBranch {
    LocalBranch {
        name: name.to_owned(),
        is_head,
        upstream: None,
        tip: tip.map(str::to_owned),
        ahead: 0,
        behind: 0,
        last_commit_timestamp: 0,
    }
}

pub fn tag(short_name: &str, tip: Option<&str>) -> Tag {
    Tag {
        name: format!("refs/tags/{short_name}"),
        short_name: short_name.to_owned(),
        tip: tip.map(str::to_owned),
    }
}

pub fn remote(remote: Option<&str>, name: &str) -> RemoteTrackingBranch {
    RemoteTrackingBranch {
        name: name.to_owned(),
        remote: remote.map(str::to_owned),
        tip: None,
    }
}

/// `main` at `c`, on `b`, on `a`, which `v1` tags.
pub fn main_at_c() -> (Refs, Vec<GraphCommit>) {
    let refs = Refs {
        head: Head::Branch("main".to_owned()),
        local: vec![local("main", true, Some("c"))],
        tags: vec![tag("v1", Some("a"))],
        ..Refs::default()
    };
    let commits = vec![commit("c", &["b"]), commit("b", &["a"]), commit("a", &[])];

    (refs, commits)
}

/// The sidebar `0 LOCAL, 1 a, 2 b, 3 gap, 4 TAGS, 5 t1 .. 9 t5`, focused on `a`.
pub fn sidebar_app() -> App {
    let refs = Refs {
        local: vec![local("a", false, None), local("b", false, None)],
        tags: (1..=5).map(|n| tag(&format!("t{n}"), None)).collect(),
        ..Refs::default()
    };
    let mut app = App::new("repo".to_owned(), &refs, Vec::new(), false);
    app.apply(Action::PreviousPane, 10);
    app
}

pub fn selected(app: &App) -> &str {
    match &app.sidebar.entries()[app.sidebar.row()] {
        Entry::Ref { label, .. } => label,
        other => panic!("a non-ref is selected: {other:?}"),
    }
}

pub fn file(path: &str) -> ChangedFile {
    ChangedFile {
        path: path.into(),
        old_path: None,
        change: Change::Modified,
    }
}

/// The WIP row's detail, with `unstaged` and `staged` files.
pub fn wip(unstaged: &[&str], staged: &[&str]) -> Detail {
    Detail::Uncommitted(Uncommitted {
        conflicted: Vec::new(),
        unstaged: unstaged.iter().map(|path| file(path)).collect(),
        staged: staged.iter().map(|path| file(path)).collect(),
    })
}

/// Commit `c`, which changed `files`.
pub fn commit_c(files: Vec<ChangedFile>) -> Detail {
    Detail::of_commit(
        blank_commit("c"),
        Changes {
            files,
            ..Changes::default()
        },
    )
}

/// The app with commit `c`'s detail shown, its files `one`, `two` and `three`, and
/// the detail pane focused.
pub fn files_app() -> App {
    let mut app = app();
    app.show_detail(
        Selection::Commit("c".to_owned()),
        Ok(commit_c(vec![file("one"), file("two"), file("three")])),
    );
    app.apply(Action::NextPane, 10);
    app
}

/// The app on the WIP row's files, `a` unstaged above `b` staged, the cursor on `a`.
pub fn wip_files_app() -> App {
    let mut app = wip_app();
    app.show_detail(Selection::Wip, Ok(wip(&["a"], &["b"])));
    app.apply(Action::NextPane, 10);
    app
}

/// The app on the WIP row's files, the one listed being `c`, which has a conflict.
pub fn conflicted_files_app() -> App {
    let mut app = wip_app();
    let conflicted = Uncommitted {
        conflicted: vec![file("c")],
        ..Uncommitted::default()
    };
    app.show_detail(Selection::Wip, Ok(Detail::Uncommitted(conflicted)));
    app.apply(Action::NextPane, 10);
    app
}

/// The app on the WIP row's files with the diff of `a`, unstaged, open on its two
/// hunks.
pub fn unstaged_diff_app() -> App {
    let mut app = wip_files_app();
    app.apply(Action::Open, 10);
    app.show_diff(Changeset::Unstaged, "a".into(), Ok(two_hunks()));
    app
}

/// A diff of two hunks, whose headers are its lines 0 and 4 as drawn, keeping lines
/// 1 to 3 and 9 to 10 of the file.
pub fn two_hunks() -> FileDiff {
    let kept = |header: &str, lines: std::ops::RangeInclusive<u32>| {
        let start = *lines.start();
        let lines = lines
            .map(|line| diff_line(Origin::Context, "", Some(line), Some(line)))
            .collect();

        hunk(header, start, lines)
    };
    FileDiff {
        binary: false,
        hunks: vec![
            kept("@@ -1,3 +1,3 @@", 1..=3),
            kept("@@ -9,2 +9,2 @@", 9..=10),
        ],
    }
}

pub fn two_hunks_app() -> App {
    let mut app = files_app();
    app.apply(Action::Open, 10);
    app.show_diff(Changeset::Commit(oid("c")), "one".into(), Ok(two_hunks()));
    app
}
