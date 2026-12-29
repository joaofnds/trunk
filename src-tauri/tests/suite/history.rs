use trunk_git::commit_id::CommitId;
use trunk_git::error::Code;
use trunk_git::graph_input::RefVisibility;
use trunk_git::search::MatchType;

use crate::common::context::TestContext;

#[test]
fn a_search_names_the_parts_of_each_commit_that_matched_newest_first() {
    let mut context = TestContext::builder()
        .with_file("notes.txt", "notes")
        .with_commit("Add notes\n\nWhat the test plan has to cover.")
        .with_branch("test-notes")
        .with_file("plan.txt", "plan")
        .with_commit("Write the test plan")
        .build();
    context.populate_cache();

    let found: Vec<_> = context
        .search_commits("test")
        .into_iter()
        .map(|result| (result.oid.to_string(), result.match_types))
        .collect();

    assert_eq!(
        found,
        [
            (
                context.resolve_ref("main").unwrap(),
                vec![MatchType::Message, MatchType::Author]
            ),
            (
                context.resolve_ref("test-notes").unwrap(),
                vec![MatchType::Message, MatchType::Ref, MatchType::Author]
            ),
        ]
    );
}

#[test]
fn a_blank_search_finds_nothing() {
    let mut context = TestContext::builder()
        .with_file("notes.txt", "notes")
        .with_commit("Add notes")
        .build();
    context.populate_cache();

    assert!(context.search_commits("   ").is_empty());
}

#[test]
fn a_commit_that_cannot_be_read_leaves_the_others_their_stats() {
    let context = TestContext::builder()
        .with_file("a.txt", "one\ntwo\n")
        .with_commit("init")
        .build();

    let repo = context.repo();
    let held = CommitId::from(repo.head().unwrap().target().unwrap());
    let missing = CommitId::from(git2::Oid::ZERO_SHA1);

    let stats = context.commit_stats_batch(&[held, missing]).unwrap();

    assert_eq!(stats.keys().collect::<Vec<_>>(), [&held]);
}

#[test]
fn a_repository_that_will_not_open_has_unknown_stats_and_never_none() {
    let context = TestContext::builder()
        .with_file("a.txt", "one\n")
        .with_commit("init")
        .build();
    let head = CommitId::from(context.repo().head().unwrap().target().unwrap());
    std::fs::remove_file(context.repo_path().join(".git/HEAD")).unwrap();

    let stats = context.commit_stats_batch(&[head]);

    assert_eq!(stats.unwrap_err().code, Code::GitNotFound);
}

#[test]
fn a_page_of_commits_gives_each_its_own_stats() {
    let commits = 1..=25;
    let mut builder = TestContext::builder();
    for lines in commits.clone() {
        builder
            .with_file(&format!("{lines}.txt"), &"line\n".repeat(lines))
            .with_commit(&format!("add {lines} lines"));
    }
    let context = builder.build();
    let repo = context.repo();
    let mut walk = repo.revwalk().unwrap();
    walk.push_head().unwrap();
    let oids: Vec<CommitId> = walk.map(|oid| oid.unwrap().into()).collect();

    let stats = context.commit_stats_batch(&oids).unwrap();

    let insertions: Vec<_> = oids.iter().map(|oid| stats[oid].insertions).collect();
    assert_eq!(insertions, commits.rev().collect::<Vec<_>>());
}

#[test]
fn a_visibility_change_re_lays_out_the_cached_graph_without_the_repository() {
    let mut context = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "feature work")
        .with_commit("Feature commit")
        .checkout("main")
        .build();
    context.populate_cache();
    let cached = context.cache_map.get(context.path()).unwrap().clone();
    let mut hidden = RefVisibility::default();
    hidden.hidden_refs.insert("refs/heads/feature".to_owned());
    let toggled = cached.with_visibility(hidden.clone());

    let toggled_layout = toggled.layout();
    let summaries: Vec<&str> = toggled_layout
        .commits
        .iter()
        .map(|c| c.summary.as_str())
        .collect();
    assert_eq!(summaries, ["Initial commit"]);
    assert_eq!(toggled.visibility(), &hidden);
}
