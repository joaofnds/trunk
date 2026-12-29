use trunk_git::commit_id::CommitId;
use trunk_git::diff::Origin;
use trunk_git::error::{Code, TrunkError};
use trunk_git::graph_layout::GraphCommit;
use trunk_git::refs::{Head, LocalBranch, Refs, RemoteTrackingBranch, Tag};
use trunk_git::remote_name::RemoteName;
use trunk_git::status::{Change, ChangedFile, WorkingTree};
use trunk_git::test_rows::blank_row;

use crate::app::{Action, App, Entry, History};
use crate::detail::{Changes, Changeset, Detail, Group, Selection};
use crate::diff::FileDiff;
use crate::fixture::{blank_commit, diff_line, hunk};

pub(crate) fn unread() -> TrunkError {
    TrunkError::new(Code::NotFound, "unread")
}

pub(crate) fn commit(digit: char, parents: &[char]) -> GraphCommit {
    GraphCommit {
        summary: format!("commit {digit}"),
        author_name: "Ada Lovelace".to_owned(),
        author_timestamp: 1,
        parent_oids: parents.iter().copied().map(CommitId::repeating).collect(),
        in_head_chain: true,
        ..blank_row(CommitId::repeating(digit))
    }
}

pub(crate) fn app() -> App {
    App::new("repo".to_owned(), main_at_c())
}

pub(crate) fn wip_app() -> App {
    let history = History {
        worktree_dirty: true,
        ..main_at_c()
    };

    App::new("repo".to_owned(), history)
}

pub(crate) fn local(name: &str, tip: Option<char>) -> LocalBranch {
    LocalBranch {
        name: name.parse().unwrap(),
        is_head: false,
        upstream: None,
        tip: tip.map(CommitId::repeating),
        ahead: 0,
        behind: 0,
        last_commit_timestamp: 0,
    }
}

pub(crate) fn tag(short_name: &str, tip: Option<char>) -> Tag {
    Tag {
        ref_name: format!("refs/tags/{short_name}"),
        short_name: short_name.to_owned(),
        tip: tip.map(CommitId::repeating),
    }
}

pub(crate) fn remote(remote: Option<&str>, name: &str) -> RemoteTrackingBranch {
    RemoteTrackingBranch {
        short_name: name.to_owned(),
        remote: remote.map(|remote| RemoteName(remote.to_owned())),
        tip: None,
    }
}

pub(crate) fn main_at_c() -> History {
    let refs = Refs {
        head: Head::Branch("main".parse().unwrap()),
        local: vec![LocalBranch {
            is_head: true,
            ..local("main", Some('c'))
        }],
        tags: vec![tag("v1", Some('a'))],
        ..Refs::default()
    };
    let commits = vec![commit('c', &['b']), commit('b', &['a']), commit('a', &[])];

    History {
        refs,
        commits,
        worktree_dirty: false,
    }
}

pub(crate) fn refs_alone(refs: Refs) -> History {
    History {
        refs,
        ..History::default()
    }
}

pub(crate) fn sidebar_app() -> App {
    let refs = Refs {
        local: vec![local("a", None), local("b", None)],
        tags: (1..=5).map(|n| tag(&format!("t{n}"), None)).collect(),
        ..Refs::default()
    };
    let mut app = App::new("repo".to_owned(), refs_alone(refs));
    app.apply(Action::PreviousPane, 10);

    app
}

pub(crate) fn selected(app: &App) -> &str {
    match &app.sidebar.entries()[app.sidebar.row()] {
        Entry::Ref { label, .. } => label,
        other => panic!("a non-ref is selected: {other:?}"),
    }
}

pub(crate) fn file(path: &str) -> ChangedFile {
    ChangedFile {
        path: path.into(),
        old_path: None,
        change: Change::Modified,
    }
}

pub(crate) fn wip(unstaged: &[&str], staged: &[&str]) -> Detail {
    Detail::Uncommitted(WorkingTree {
        conflicted: Vec::new(),
        unstaged: unstaged.iter().map(|path| file(path)).collect(),
        staged: staged.iter().map(|path| file(path)).collect(),
    })
}

pub(crate) fn commit_c(files: Vec<ChangedFile>) -> Detail {
    Detail::of_commit(
        blank_commit(CommitId::repeating('c')),
        Changes {
            files,
            ..Changes::default()
        },
    )
}

pub(crate) fn files_app() -> App {
    let mut app = app();
    app.show_detail(
        Selection::Commit(CommitId::repeating('c')),
        Ok(commit_c(vec![file("one"), file("two"), file("three")])),
    );
    app.apply(Action::NextPane, 10);

    app
}

pub(crate) fn wip_files_app() -> App {
    let mut app = wip_app();
    app.show_detail(Selection::Wip, Ok(wip(&["a"], &["b"])));
    app.apply(Action::NextPane, 10);

    app
}

pub(crate) fn conflicted_files_app() -> App {
    let mut app = wip_app();
    let conflicted = WorkingTree {
        conflicted: vec![file("c")],
        ..WorkingTree::default()
    };
    app.show_detail(Selection::Wip, Ok(Detail::Uncommitted(conflicted)));
    app.apply(Action::NextPane, 10);

    app
}

pub(crate) fn unstaged_diff_app() -> App {
    let mut app = wip_files_app();
    app.apply(Action::Open, 10);
    app.show_diff(
        Changeset::Uncommitted(Group::Unstaged),
        "a".into(),
        Ok(two_hunks()),
    );

    app
}

pub(crate) fn two_hunks() -> FileDiff {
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

pub(crate) fn two_hunks_app() -> App {
    let mut app = files_app();
    app.apply(Action::Open, 10);
    app.show_diff(
        Changeset::Commit(CommitId::repeating('c')),
        "one".into(),
        Ok(two_hunks()),
    );

    app
}
