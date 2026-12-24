use trunk_git::commit::{Commit, Signature};
use trunk_git::diff::Origin;
use trunk_git::error::TrunkError;
use trunk_git::refs::{Head, LocalBranch, Refs};
use trunk_git::status::Change;
use trunk_git::types::{GraphCommit, RefLabel, RefType};

use crate::app::{Action, App};
use crate::detail::{ChangedFile, Changes, Changeset, Detail, RepoPath, Selection, Uncommitted};
use crate::diff::FileDiff;
use crate::fixture::{blank_commit, diff_line, hunk, oid};
use crate::ui::tests::drawing::{NOW, cells};

pub fn commit() -> GraphCommit {
    let main = RefLabel {
        name: "refs/heads/main".to_owned(),
        short_name: "main".to_owned(),
        ref_type: RefType::LocalBranch,
        is_head: true,
        color_index: 0,
    };
    GraphCommit {
        oid: "c".to_owned(),
        short_oid: "abc1234".to_owned(),
        summary: "feat: add search".to_owned(),
        body: None,
        author_name: "Ada Lovelace".to_owned(),
        author_email: String::new(),
        author_timestamp: NOW.as_secs().cast_signed() - 95 * 24 * 60 * 60,
        parent_oids: Vec::new(),
        column: 0,
        color_index: 0,
        edges: Vec::new(),
        refs: vec![main],
        is_head: true,
        is_merge: false,
        is_branch_tip: true,
        is_stash: false,
        in_head_chain: true,
        lane_ref: None,
    }
}

pub fn app() -> App {
    app_of(commit())
}

pub fn app_of(commit: GraphCommit) -> App {
    let refs = Refs {
        head: Head::Branch("main".to_owned()),
        local: vec![LocalBranch {
            name: "main".to_owned(),
            is_head: true,
            upstream: None,
            tip: Some("c".to_owned()),
            ahead: 0,
            behind: 0,
            last_commit_timestamp: 0,
        }],
        ..Refs::default()
    };

    let mut app = App::new("trunk".to_owned(), &refs, vec![commit], false);
    // The graph's tests measure its columns across the width the detail pane leaves.
    app.apply(Action::ToggleDetail, 1);
    app
}

pub fn detail_commit() -> Commit {
    Commit {
        summary: "feat: add search".to_owned(),
        body: Some("Why it matters.".to_owned()),
        author: Signature {
            name: "Ada Lovelace".to_owned(),
            email: "ada@example.invalid".to_owned(),
            time: 1_796_343_240,
            offset_minutes: 0,
        },
        parents: vec![oid("1111111aaaa"), oid("2222222bbbb")],
        ..blank_commit("1234567890abcdef")
    }
}

pub fn changed(path: &str, old_path: Option<&str>, change: Change) -> ChangedFile {
    ChangedFile {
        path: path.into(),
        old_path: old_path.map(RepoPath::from),
        change,
    }
}

pub fn detail_changes() -> Changes {
    Changes {
        files: vec![
            changed("src/app.rs", None, Change::Modified),
            changed("src/new.rs", Some("src/old.rs"), Change::Renamed),
            changed("README.md", None, Change::New),
        ],
        insertions: 12,
        deletions: 4,
    }
}

/// The app with its detail pane shown, holding `read` for the selected commit `c`.
pub fn detail_app(read: Result<Detail, TrunkError>) -> App {
    let mut app = app();
    app.apply(Action::ToggleDetail, 1);
    app.show_detail(Selection::Commit("c".to_owned()), read);
    app
}

/// The app on a worktree with uncommitted changes, its detail pane showing `changes`
/// for the selected WIP row.
pub fn wip_app(changes: Uncommitted) -> App {
    let mut app = App::new("trunk".to_owned(), &Refs::default(), vec![commit()], true);
    app.show_detail(Selection::Wip, Ok(Detail::Uncommitted(changes)));
    app
}

/// The detail pane's columns of the screen, which on a 132-cell screen are its last 40.
pub fn detail_pane(app: &mut App, height: u16) -> Vec<String> {
    cells(app, 132, height)
        .into_iter()
        .map(|row| row[92..].concat())
        .collect()
}

/// `a.rs` changed on both sides and `new.rs` untracked, with `conflicted` conflicts.
pub fn uncommitted(conflicted: Vec<ChangedFile>) -> Uncommitted {
    Uncommitted {
        conflicted,
        unstaged: vec![
            changed("a.rs", None, Change::Modified),
            changed("new.rs", None, Change::New),
        ],
        staged: vec![changed("a.rs", None, Change::Modified)],
    }
}

pub fn sample_diff() -> FileDiff {
    FileDiff {
        binary: false,
        hunks: vec![hunk(
            "@@ -9,3 +9,3 @@ fn main()",
            9,
            vec![
                diff_line(Origin::Context, "let a = 1;", Some(9), Some(9)),
                diff_line(Origin::Delete, "let b = 2;", Some(10), None),
                diff_line(Origin::Add, "let b = 3;", None, Some(10)),
                diff_line(Origin::Context, "\tlet c;", Some(11), Some(11)),
            ],
        )],
    }
}

/// The app with the detail of [`detail_changes`] shown and the diff of its first
/// file, `src/app.rs`, open and focused.
pub fn diff_app(read: Result<FileDiff, TrunkError>) -> App {
    let mut app = detail_app(Ok(Detail::of_commit(detail_commit(), detail_changes())));
    app.apply(Action::NextPane, 1);
    app.apply(Action::Open, 1);
    app.show_diff(
        Changeset::Commit(detail_commit().oid),
        "src/app.rs".into(),
        read,
    );
    app
}
