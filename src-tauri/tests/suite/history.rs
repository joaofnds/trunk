use crate::common::context::TestContext;
use trunk_git::commit_id::CommitId;
use trunk_git::error::Code;
use trunk_git::graph_input::RefVisibility;
use trunk_git::search::MatchType;
use trunk_git::test_repo::{commit_files, leave_out};
use trunk_lib::diff_stat::DiffStat;

#[test]
fn a_search_names_the_parts_of_each_commit_that_matched_newest_first() {
    let mut ctx = TestContext::builder()
        .with_file("notes.txt", "notes")
        .with_commit("Add notes\n\nWhat the test plan has to cover.")
        .with_branch("test-notes")
        .with_file("plan.txt", "plan")
        .with_commit("Write the test plan")
        .build();
    ctx.populate_cache();

    let found: Vec<_> = ctx
        .search_commits("test")
        .into_iter()
        .map(|result| (result.oid.to_string(), result.match_types))
        .collect();

    assert_eq!(
        found,
        [
            (
                ctx.resolve_ref("main").unwrap(),
                vec![MatchType::Message, MatchType::Author]
            ),
            (
                ctx.resolve_ref("test-notes").unwrap(),
                vec![MatchType::Message, MatchType::Ref, MatchType::Author]
            ),
        ]
    );
}

#[test]
fn a_blank_search_finds_nothing() {
    let mut ctx = TestContext::builder()
        .with_file("notes.txt", "notes")
        .with_commit("Add notes")
        .build();
    ctx.populate_cache();

    assert!(ctx.search_commits("   ").is_empty());
}

#[test]
fn commit_stat_counts_insertions_and_deletions() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "alpha\nbeta\ngamma\n")
        .with_commit("init")
        .with_file("a.txt", "alpha\nBETA\ngamma\ndelta\n")
        .with_commit("edit")
        .build();

    let repo = ctx.repo();
    let head_oid = repo.head().unwrap().target().unwrap().to_string();
    drop(repo);

    let stat = ctx.commit_stat(&head_oid).expect("commit_stat failed");
    assert_eq!(
        stat.insertions, 2,
        "BETA replaces beta (+1) and delta added (+1)"
    );
    assert_eq!(stat.deletions, 1, "beta removed");
    assert_eq!(stat.files_changed, 1);
}

#[test]
fn commit_stat_root_commit_is_all_insertions() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\ntwo\nthree\n")
        .with_commit("init")
        .build();

    let repo = ctx.repo();
    let head_oid = repo.head().unwrap().target().unwrap().to_string();
    drop(repo);

    let stat = ctx.commit_stat(&head_oid).expect("commit_stat failed");
    assert_eq!(stat.insertions, 3, "root diffs against the empty tree");
    assert_eq!(stat.deletions, 0);
    assert_eq!(stat.files_changed, 1);
}

#[test]
fn commit_stat_merge_uses_first_parent() {
    // main advances after the branch point, so a first-parent diff (the only
    // correct one) differs from a combined or second-parent diff.
    let ctx = TestContext::builder()
        .with_file("a.txt", "main1\n")
        .with_commit("init main")
        .with_branch("feature")
        .checkout("feature")
        .with_file("b.txt", "feature1\n")
        .with_commit("feature work")
        .checkout("main")
        .with_file("a.txt", "main1\nmain2\n")
        .with_commit("advance main")
        .merge("feature")
        .build();

    let repo = ctx.repo();
    let head_oid = repo.head().unwrap().target().unwrap().to_string();
    drop(repo);

    let stat = ctx.commit_stat(&head_oid).expect("commit_stat failed");
    assert_eq!(stat.insertions, 1, "only b.txt added vs first parent");
    assert_eq!(stat.deletions, 0);
    assert_eq!(stat.files_changed, 1, "a.txt unchanged vs first parent");
}

#[test]
fn commit_stat_detects_rename_as_zero_lines() {
    let ctx = TestContext::builder()
        .with_file("old.txt", "l1\nl2\nl3\nl4\nl5\n")
        .with_commit("add old")
        .build();

    commit_files(
        &ctx.repo(),
        &[("old.txt", None), ("new.txt", Some("l1\nl2\nl3\nl4\nl5\n"))],
    );
    let rename_oid = ctx.resolve_ref("HEAD").unwrap();

    let stat = ctx.commit_stat(&rename_oid).expect("commit_stat failed");
    assert_eq!(stat.insertions, 0, "pure rename has no line changes");
    assert_eq!(stat.deletions, 0, "pure rename has no line changes");
    assert_eq!(stat.files_changed, 1, "the renamed file still counts");
}

#[test]
fn commit_stat_binary_file_has_zero_lines_but_counts_file() {
    let binary: Vec<u8> = (0u8..=255).collect();
    let ctx = TestContext::builder()
        .with_file("readme.txt", "hello\n")
        .with_commit("init")
        .with_binary_file("blob.bin", &binary)
        .with_commit("add binary")
        .build();

    let repo = ctx.repo();
    let head_oid = repo.head().unwrap().target().unwrap().to_string();
    drop(repo);

    let stat = ctx.commit_stat(&head_oid).expect("commit_stat failed");
    assert_eq!(stat.insertions, 0, "binary contributes no line count");
    assert_eq!(stat.deletions, 0, "binary contributes no line count");
    assert!(
        stat.files_changed >= 1,
        "binary file still counts as changed"
    );
}

#[test]
fn a_commit_that_cannot_be_read_leaves_the_others_their_stats() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\ntwo\n")
        .with_commit("init")
        .build();

    let repo = ctx.repo();
    let held = CommitId::from(repo.head().unwrap().target().unwrap());
    let missing = CommitId::from(git2::Oid::ZERO_SHA1);

    let stats = ctx.commit_stats_batch(&[held, missing]).unwrap();

    assert_eq!(stats.keys().collect::<Vec<_>>(), [&held]);
}

#[test]
fn a_repository_that_will_not_open_has_unknown_stats_and_never_none() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\n")
        .with_commit("init")
        .build();
    let head = CommitId::from(ctx.repo().head().unwrap().target().unwrap());
    std::fs::remove_file(ctx.repo_path().join(".git/HEAD")).unwrap();

    let stats = ctx.commit_stats_batch(&[head]);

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
    let ctx = builder.build();
    let repo = ctx.repo();
    let mut walk = repo.revwalk().unwrap();
    walk.push_head().unwrap();
    let oids: Vec<CommitId> = walk.map(|oid| oid.unwrap().into()).collect();

    let stats = ctx.commit_stats_batch(&oids).unwrap();

    let insertions: Vec<_> = oids.iter().map(|oid| stats[oid].insertions).collect();
    assert_eq!(insertions, commits.rev().collect::<Vec<_>>());
}

#[test]
fn wip_diff_stats_combines_staged_unstaged_and_untracked() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "a1\na2\na3\n")
        .with_commit("init a")
        .with_file("b.txt", "b1\nb2\nb3\n")
        .with_commit("init b")
        .build();

    std::fs::write(ctx.repo_path().join("a.txt"), "a1\na2\na3\na4\n").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("a.txt")).unwrap();
        index.write().unwrap();
    }
    std::fs::write(ctx.repo_path().join("b.txt"), "b1\nCHANGED\nb3\n").unwrap();
    std::fs::write(ctx.repo_path().join("new.txt"), "n1\nn2\n").unwrap();

    let stat = ctx.wip_diff_stats().expect("wip_diff_stats failed");
    assert_eq!(stat.insertions, 4, "a4 (+1) + b CHANGED (+1) + 2 untracked");
    assert_eq!(stat.deletions, 1, "b2 removed");
    assert_eq!(stat.files_changed, 3, "a.txt staged + b.txt + new.txt");
}

#[test]
fn wip_diff_stats_pass_over_a_file_a_sparse_checkout_leaves_out() {
    let ctx = TestContext::builder()
        .with_file("left-out.txt", "one\ntwo\n")
        .with_commit("init")
        .build();
    leave_out(&ctx.repo(), "left-out.txt");

    let stat = ctx.wip_diff_stats().unwrap();

    assert_eq!(
        stat,
        DiffStat {
            insertions: 0,
            deletions: 0,
            files_changed: 0,
        }
    );
}

#[test]
fn wip_diff_stats_dedups_a_file_changed_both_staged_and_unstaged() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "l1\nl2\nl3\n")
        .with_commit("init")
        .build();

    std::fs::write(ctx.repo_path().join("a.txt"), "l1\nl2\nl3\nSTAGED\n").unwrap();
    {
        let repo = ctx.repo();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("a.txt")).unwrap();
        index.write().unwrap();
    }
    std::fs::write(
        ctx.repo_path().join("a.txt"),
        "l1\nl2\nl3\nSTAGED\nUNSTAGED\n",
    )
    .unwrap();

    let stat = ctx.wip_diff_stats().expect("wip_diff_stats failed");
    assert_eq!(
        stat.files_changed, 1,
        "one dirty file, even though it is both staged and unstaged"
    );
}

#[test]
fn wip_diff_stats_counts_untracked_as_insertions() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "a\n")
        .with_commit("init")
        .build();

    std::fs::write(ctx.repo_path().join("fresh.txt"), "x\ny\nz\n").unwrap();

    let stat = ctx.wip_diff_stats().expect("wip_diff_stats failed");
    assert_eq!(
        stat.insertions, 3,
        "untracked file lines count as insertions"
    );
    assert_eq!(stat.deletions, 0);
    assert_eq!(stat.files_changed, 1);
}

#[test]
fn a_visibility_change_re_lays_out_the_cached_graph_without_the_repository() {
    let mut ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "feature work")
        .with_commit("Feature commit")
        .checkout("main")
        .build();
    ctx.populate_cache();
    let cached = ctx.cache_map.get(ctx.path()).unwrap().clone();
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
