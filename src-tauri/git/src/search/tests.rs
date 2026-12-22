use super::{CommitText, MatchType, Query};
use crate::types::{GraphCommit, RefLabel, RefType};

const SHA: &str = "9f3a0c1d";

fn commit<'a>(summary: &'a str, refs: &'a [RefLabel]) -> CommitText<'a> {
    CommitText {
        oid: SHA,
        summary,
        body: None,
        author_name: "Ada Lovelace",
        refs,
    }
}

fn branch(short_name: &str) -> RefLabel {
    RefLabel {
        name: format!("refs/heads/{short_name}"),
        short_name: short_name.to_owned(),
        ref_type: RefType::LocalBranch,
        is_head: false,
        color_index: 0,
    }
}

#[test]
fn a_blank_query_is_no_query() {
    assert!(Query::new(" \t ").is_none());
}

#[test]
fn a_query_shows_as_typed_without_the_spaces_around_it() {
    let query = Query::new("  Fix the Footer ").unwrap();

    assert_eq!(query.to_string(), "Fix the Footer");
}

macro_rules! matches_cases {
        ($($name:ident: $query:expr, $commit:expr => $expected:expr,)*) => {$(
            #[test]
            fn $name() {
                let query = Query::new($query).unwrap();

                assert_eq!(query.matches(&$commit), $expected);
            }
        )*};
    }

matches_cases! {
    a_query_matches_a_commit_whose_sha_starts_with_it_whatever_the_case: "9F3A",
        commit("add notes", &[]) => [MatchType::Sha],
    a_query_misses_a_sha_that_holds_it_further_in: "3a0c",
        commit("add notes", &[]) => [],
    a_query_matches_a_commit_whose_summary_holds_it_whatever_the_case: "Search",
        commit("feat: add SEARCH", &[]) => [MatchType::Message],
    a_query_matches_a_commit_whose_body_holds_it: "flaky",
        CommitText { body: Some("The test was Flaky.\n"), ..commit("fix", &[]) }
        => [MatchType::Message],
    a_query_held_by_both_summary_and_body_matches_the_message_once: "flaky",
        CommitText { body: Some("Still flaky.\n"), ..commit("fix a flaky test", &[]) }
        => [MatchType::Message],
    a_query_matches_a_commit_one_of_whose_refs_holds_it_in_its_short_name: "Feat",
        commit("add notes", &[branch("main"), branch("feature/search")]) => [MatchType::Ref],
    a_query_misses_a_ref_whose_full_name_alone_holds_it: "heads",
        commit("add notes", &[branch("main")]) => [],
    a_query_matches_a_commit_whose_author_holds_it: "lovelace",
        commit("add notes", &[]) => [MatchType::Author],
    a_query_misses_a_commit_that_holds_it_nowhere: "search",
        CommitText { body: Some("body\n"), ..commit("fix", &[branch("main")]) } => [],
    a_query_lists_what_it_matches_as_sha_message_ref_then_author: "9f",
        CommitText { author_name: "9f bot", ..commit("bump 9f", &[branch("9f")]) }
        => [MatchType::Sha, MatchType::Message, MatchType::Ref, MatchType::Author],
}

#[test]
fn a_graph_row_is_searched_by_its_own_text_and_refs() {
    let row = GraphCommit {
        oid: SHA.to_owned(),
        short_oid: SHA[..7].to_owned(),
        summary: "add notes".to_owned(),
        body: Some("Notes for the reader.\n".to_owned()),
        author_name: "Ada Lovelace".to_owned(),
        author_email: "ada@example.invalid".to_owned(),
        author_timestamp: 0,
        parent_oids: Vec::new(),
        column: 0,
        color_index: 0,
        edges: Vec::new(),
        refs: vec![branch("reader")],
        is_head: false,
        is_merge: false,
        is_branch_tip: true,
        is_stash: false,
        in_head_chain: false,
        lane_ref: None,
    };
    let query = Query::new("reader").unwrap();

    let matched = query.matches(&CommitText::from(&row));

    assert_eq!(matched, [MatchType::Message, MatchType::Ref]);
}
