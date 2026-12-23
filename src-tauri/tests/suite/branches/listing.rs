use trunk_lib::commands::branches::RefsResponse;

use crate::common::context::TestContext;

#[test]
fn list_refs_returns_local_branches() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let refs = ctx.list_refs().expect("list_refs failed");

    assert!(!refs.local.is_empty(), "expected at least 1 local branch");
    let main = refs
        .local
        .iter()
        .find(|b| b.name == "main")
        .expect("expected main branch");
    assert!(main.is_head, "expected main branch to be HEAD");
}

#[test]
fn list_refs_hides_remote_head() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    let repo = ctx.repo();
    let head = repo.head().unwrap().target().unwrap();
    repo.reference("refs/remotes/origin/main", head, false, "fetch")
        .unwrap();
    repo.reference_symbolic(
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
        false,
        "clone",
    )
    .unwrap();

    let refs = ctx.list_refs().expect("list_refs failed");

    let names: Vec<&str> = refs.remote.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["origin/main"]);
}

#[test]
fn list_refs_head_flag_tracks_current_branch() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feat")
        .build();

    ctx.checkout_branch("feat").unwrap();

    let refs = ctx.list_refs().expect("list_refs failed");

    let feat = refs
        .local
        .iter()
        .find(|b| b.name == "feat")
        .expect("expected feat branch");
    assert!(feat.is_head, "expected feat branch to be HEAD");

    let main = refs
        .local
        .iter()
        .find(|b| b.name == "main")
        .expect("expected main branch");
    assert!(!main.is_head, "expected main branch NOT to be HEAD");
}

#[test]
fn list_refs_ahead_behind_tracking() {
    // Create a repo with a local branch ahead of its tracking remote branch
    let remote_dir = tempfile::tempdir().unwrap();
    let bare = git2::Repository::init_bare(remote_dir.path()).unwrap();

    // Create initial commit in bare repo
    {
        let sig = git2::Signature::now("Test", "test@example.com").unwrap();
        let tree_oid = bare.treebuilder(None).unwrap().write().unwrap();
        let tree = bare.find_tree(tree_oid).unwrap();
        bare.commit(Some("refs/heads/main"), &sig, &sig, "init", &tree, &[])
            .unwrap();
    }

    // Clone into working repo
    let work_dir = tempfile::tempdir().unwrap();
    let fetch_opts = git2::FetchOptions::new();
    let repo = git2::build::RepoBuilder::new()
        .branch("main")
        .fetch_options(fetch_opts)
        .clone(remote_dir.path().to_str().unwrap(), work_dir.path())
        .unwrap();

    // Make a local commit so main is ahead by 1
    {
        let sig = git2::Signature::now("Test", "test@example.com").unwrap();
        std::fs::write(work_dir.path().join("file.txt"), "content").unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("file.txt")).unwrap();
        index.write().unwrap();
        let tree_oid = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_oid).unwrap();
        let parent = repo
            .find_commit(repo.head().unwrap().target().unwrap())
            .unwrap();
        repo.commit(
            Some("refs/heads/main"),
            &sig,
            &sig,
            "local",
            &tree,
            &[&parent],
        )
        .unwrap();
    }

    let refs = RefsResponse::read(&mut git2::Repository::open(work_dir.path()).unwrap()).unwrap();
    let main = refs
        .local
        .iter()
        .find(|b| b.name == "main")
        .expect("expected main branch");

    assert!(
        main.upstream.is_some(),
        "main should have upstream tracking"
    );
    assert_eq!(main.ahead, 1, "main should be 1 ahead of remote");
    assert_eq!(main.behind, 0, "main should be 0 behind remote");
}
