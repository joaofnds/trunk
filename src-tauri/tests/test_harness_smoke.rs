mod common;

use common::context::TestContext;
use trunk_git::test_repo::RepositoryBuilder;

#[test]
fn builder_creates_repo_with_initial_commit() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    ctx.assert_commit_count(1);
    ctx.assert_head_message("Initial commit");
    ctx.assert_file_content("README.md", "hello");
}

#[test]
fn builder_creates_branch_and_merge() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "work")
        .with_commit("Feature work")
        .checkout("main")
        .merge("feature")
        .build();

    ctx.assert_head_at("main");
    ctx.assert_branch_exists("feature");
    // merge commit + feature commit + initial = 3 commits on main
    ctx.assert_commit_count(3);
}

#[test]
fn builder_merges_onto_the_commit_just_before_it() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "work")
        .with_commit("Feature work")
        .checkout("main")
        .with_file("README.md", "hello again")
        .with_commit("Main work")
        .merge("feature")
        .build();

    let repo = ctx.repo();
    let merge = repo.head().unwrap().peel_to_commit().unwrap();
    let parents: Vec<String> = merge
        .parents()
        .map(|parent| parent.message().unwrap().to_owned())
        .collect();
    assert_eq!(parents, ["Main work", "Feature work"]);
}

#[test]
fn builder_creates_conflict_state() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "original")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature version")
        .with_commit("Feature change")
        .checkout("main")
        .with_file("file.txt", "main version")
        .with_commit("Main change")
        .with_conflict("feature")
        .build();

    ctx.assert_conflict_state();
}

#[test]
fn builder_creates_tag() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_tag("v1.0.0")
        .build();

    ctx.assert_tag_exists("v1.0.0");
}

#[test]
fn builder_creates_binary_file() {
    let ctx = TestContext::builder()
        .with_binary_file("image.png", &[0x89, 0x50, 0x4E, 0x47])
        .with_commit("Add binary file")
        .build();

    let content = std::fs::read(ctx.repo_path().join("image.png")).unwrap();
    assert_eq!(content, vec![0x89, 0x50, 0x4E, 0x47]);
}

#[test]
fn empty_context_has_no_commits() {
    let ctx = TestContext::new_empty();
    let repo = ctx.repo();
    assert!(repo.head().is_err(), "expected empty repo to have no HEAD");
}

#[test]
fn status_clean_after_commit() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    ctx.assert_status_clean();
}

/// Committer times on `main`, oldest first.
fn commit_times(ctx: &TestContext) -> Vec<i64> {
    let repo = ctx.repo();
    let mut walk = repo.revwalk().unwrap();
    walk.push_head().unwrap();
    let mut times: Vec<i64> = walk
        .map(|oid| repo.find_commit(oid.unwrap()).unwrap().time().seconds())
        .collect();
    times.reverse();
    times
}

#[test]
fn builder_pins_the_commit_timestamps_the_caller_chose() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "a")
        .with_commit_at("First", 1_700_000_000)
        .with_file("b.txt", "b")
        .with_commit_at("Second", 1_700_086_400)
        .build();

    assert_eq!(commit_times(&ctx), vec![1_700_000_000, 1_700_086_400]);
}

#[test]
fn a_pinned_commit_leaves_day_spacing_untouched() {
    let pinned = TestContext::builder()
        .with_file("a.txt", "a")
        .with_commit_at("Pinned", 1_700_000_000)
        .with_file("b.txt", "b")
        .with_commit("Spaced")
        .build();
    let spaced = TestContext::builder()
        .with_file("b.txt", "b")
        .with_commit("Spaced")
        .build();

    assert_eq!(commit_times(&pinned)[1], commit_times(&spaced)[0]);
}

/// A history with a branch, a merge, a push and a stash.
fn every_seed_step(
    builder: &mut RepositoryBuilder<TestContext>,
) -> &mut RepositoryBuilder<TestContext> {
    builder
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "work")
        .with_commit("Feature work")
        .checkout("main")
        .with_file("README.md", "hello again")
        .with_commit("Main work")
        .merge("feature")
        .with_remote("origin")
        .with_pushed("origin", "main")
        .with_stash(Some("parked"))
}

fn loose_object_dirs(ctx: &TestContext) -> Vec<String> {
    std::fs::read_dir(ctx.repo_path().join(".git/objects"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.len() == 2 && name.chars().all(|c| c.is_ascii_hexdigit()))
        .collect()
}

fn pack_files(ctx: &TestContext) -> usize {
    std::fs::read_dir(ctx.repo_path().join(".git/objects/pack"))
        .unwrap()
        .filter(|entry| entry.as_ref().unwrap().path().extension() == Some("pack".as_ref()))
        .count()
}

/// Every ref's name and target, sorted.
fn ref_targets(ctx: &TestContext) -> Vec<(String, git2::Oid)> {
    let repo = ctx.repo();
    let mut targets: Vec<(String, git2::Oid)> = repo
        .references()
        .unwrap()
        .map(|reference| {
            let reference = reference.unwrap();
            (
                reference.name().unwrap().to_string(),
                reference.target().unwrap(),
            )
        })
        .collect();
    targets.sort();
    targets
}

#[test]
fn a_packed_build_writes_one_pack_and_no_loose_object() {
    let ctx = every_seed_step(TestContext::builder().packed()).build();

    assert_eq!(loose_object_dirs(&ctx), Vec::<String>::new());
    assert_eq!(pack_files(&ctx), 1);
}

#[test]
fn a_packed_build_reads_back_every_object_its_refs_reach() {
    let ctx = every_seed_step(TestContext::builder().packed()).build();
    let repo = ctx.repo();
    let mut walk = repo.revwalk().unwrap();
    walk.push_glob("*").unwrap();

    let mut entries = 0;
    for oid in walk {
        let tree = repo.find_commit(oid.unwrap()).unwrap().tree().unwrap();
        tree.walk(git2::TreeWalkMode::PreOrder, |_, entry| {
            repo.find_object(entry.id(), None).unwrap();
            entries += 1;
            git2::TreeWalkResult::Ok
        })
        .unwrap();
    }

    assert!(entries > 0, "the walk reached no tree entry");
}

#[test]
fn a_packed_build_leaves_every_blob_the_index_names() {
    let ctx = every_seed_step(TestContext::builder().packed()).build();
    let repo = ctx.repo();

    let missing: Vec<String> = repo
        .index()
        .unwrap()
        .iter()
        .filter(|entry| repo.find_blob(entry.id).is_err())
        .map(|entry| String::from_utf8_lossy(&entry.path).into_owned())
        .collect();

    assert_eq!(missing, Vec::<String>::new());
}

#[test]
fn a_packed_build_produces_the_history_a_loose_build_does() {
    let loose = every_seed_step(&mut TestContext::builder()).build();
    let packed = every_seed_step(TestContext::builder().packed()).build();

    assert_eq!(ref_targets(&packed), ref_targets(&loose));
}

#[test]
fn a_packed_build_leaves_the_index_matching_its_last_commit() {
    let ctx = TestContext::builder()
        .packed()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    ctx.assert_status_clean();
}

#[test]
fn a_packed_build_with_no_commits_succeeds() {
    let ctx = TestContext::builder().packed().build();

    assert!(ctx.repo().head().is_err(), "expected no HEAD");
}

#[test]
#[should_panic(expected = "a packed build cannot hold a conflict")]
fn a_packed_build_refuses_a_conflict() {
    let _refused = TestContext::builder()
        .packed()
        .with_conflict("feature")
        .build();
}

#[test]
fn checking_out_a_branch_removes_a_file_only_the_previous_branch_tracks() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .with_file("main-only.txt", "main")
        .with_commit("Main work")
        .checkout("feature")
        .build();

    assert!(!ctx.repo_path().join("main-only.txt").exists());
    ctx.assert_status_clean();
}
