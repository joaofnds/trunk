use trunk_git::commit_id::CommitId;
use trunk_git::graph_layout::GraphCommit;
use trunk_git::refs::Refs;
use trunk_git::test_rows::blank_row;

use crate::app::{Action, App};

fn commit_titled(digit: char, summary: &str) -> GraphCommit {
    GraphCommit {
        summary: summary.to_owned(),
        author_name: "Ada Lovelace".to_owned(),
        ..blank_row(CommitId::repeating(digit))
    }
}

pub(super) fn searched_commits() -> Vec<GraphCommit> {
    vec![
        commit_titled('e', "feat: draw the graph"),
        commit_titled('d', "fix: the footer"),
        commit_titled('c', "docs: the readme"),
        commit_titled('b', "fix: the scroll"),
        commit_titled('a', "feat: first"),
    ]
}

pub(super) fn search_app() -> App {
    App::new(
        "repo".to_owned(),
        &Refs::default(),
        searched_commits(),
        false,
    )
}

pub(super) fn search(app: &mut App, query: &str) {
    app.apply(Action::Find, 10);
    for character in query.chars() {
        app.apply(Action::Type(character), 10);
    }
    app.apply(Action::Open, 10);
}
