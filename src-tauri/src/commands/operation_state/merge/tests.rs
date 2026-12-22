use super::*;
use git2::{Repository, Signature};
use std::path::PathBuf;
use tempfile::TempDir;

// Temp-repo harness (mirrors review/src/doc.rs make_repo). Real git2 +
// tempfile, no mocks (classical TDD). The code-under-test shells out to
// `git`, so the repo config must carry a committer identity — git2
// Signatures do not satisfy the subprocess `git commit`.

fn make_repo() -> (TempDir, Repository) {
    let dir = TempDir::new().unwrap();
    let repo = Repository::init(dir.path()).unwrap();
    {
        let mut config = repo.config().unwrap();
        config.set_str("user.name", "Test").unwrap();
        config.set_str("user.email", "test@example.com").unwrap();
    }
    (dir, repo)
}

fn sig() -> Signature<'static> {
    Signature::new("Test", "test@example.com", &git2::Time::new(0, 0)).unwrap()
}

/// Path string used to key the `state_map` (what `open_repo` looks up).
fn path_str(dir: &TempDir) -> String {
    dir.path().to_str().unwrap().to_string()
}

fn state_map_for(dir: &TempDir) -> OpenRepos {
    OpenRepos::from_iter([(path_str(dir), dir.path().to_path_buf())])
}

/// Commit `file`=`content` onto `parents`, carrying the first parent's tree
/// forward so existing files persist (a faithful linear history, not an
/// implicit delete of every other path).
fn commit_file(
    repo: &Repository,
    message: &str,
    parents: &[git2::Oid],
    file: &str,
    content: &[u8],
) -> git2::Oid {
    let blob_oid = repo.blob(content).unwrap();
    // Seed the treebuilder from the first parent's tree so prior files remain.
    let base_tree = parents
        .first()
        .map(|oid| repo.find_commit(*oid).unwrap().tree().unwrap());
    let mut builder = repo.treebuilder(base_tree.as_ref()).unwrap();
    builder
        .insert(file, blob_oid, git2::FileMode::Blob.into())
        .unwrap();
    let tree = repo.find_tree(builder.write().unwrap()).unwrap();
    let parent_commits: Vec<_> = parents
        .iter()
        .map(|oid| repo.find_commit(*oid).unwrap())
        .collect();
    let parent_refs: Vec<&git2::Commit> = parent_commits.iter().collect();
    let s = sig();
    repo.commit(Some("HEAD"), &s, &s, message, &tree, &parent_refs)
        .unwrap()
}

/// Point `branch` at `oid` (creating it) without moving HEAD.
fn set_branch(repo: &Repository, branch: &str, oid: git2::Oid) {
    let commit = repo.find_commit(oid).unwrap();
    repo.branch(branch, &commit, true).unwrap();
}

fn merge_head_path(dir: &TempDir) -> PathBuf {
    dir.path().join(".git").join("MERGE_HEAD")
}

fn read_merge_msg(dir: &TempDir) -> String {
    std::fs::read_to_string(dir.path().join(".git").join("MERGE_MSG")).unwrap()
}

/// A repo where `feature` is strictly ahead of `main` (no divergence) so a
/// merge is a pure fast-forward. HEAD stays on `main`.
fn ff_repo() -> (TempDir, Repository) {
    // init.defaultBranch is honored by Repository::init: the first commit on
    // HEAD establishes `main` (or whatever the default is) — no force needed.
    let (dir, repo) = make_repo();
    let base = commit_file(&repo, "base", &[], "base.txt", b"base\n");
    // feature advances strictly ahead of main.
    let ahead = commit_file(&repo, "ahead", &[base], "ahead.txt", b"ahead\n");
    set_branch(&repo, "feature", ahead);
    // Rewind HEAD back to base so feature is strictly ahead (ff-able).
    repo.reset(
        &repo.find_object(base, None).unwrap(),
        git2::ResetType::Hard,
        None,
    )
    .unwrap();
    (dir, repo)
}

/// Divergent branches that merge cleanly (different files). HEAD on `main`.
fn clean_divergent_repo() -> (TempDir, Repository) {
    let (dir, repo) = make_repo();
    let base = commit_file(&repo, "base", &[], "base.txt", b"base\n");
    // feature: add feature.txt
    let feat = commit_file(&repo, "feat", &[base], "feature.txt", b"feature\n");
    set_branch(&repo, "feature", feat);
    // main diverges: rewind to base, add main.txt
    repo.reset(
        &repo.find_object(base, None).unwrap(),
        git2::ResetType::Hard,
        None,
    )
    .unwrap();
    commit_file(&repo, "main change", &[base], "main.txt", b"main\n");
    // Sync worktree + index to the new HEAD so subprocess `git merge` sees a
    // clean tree (commit_file writes the object DB only).
    repo.checkout_head(Some(git2::build::CheckoutBuilder::new().force()))
        .unwrap();
    (dir, repo)
}

/// Conflicting divergent branches (same file, different content). HEAD on `main`.
fn conflict_divergent_repo() -> (TempDir, Repository) {
    let (dir, repo) = make_repo();
    let base = commit_file(&repo, "base", &[], "f.txt", b"base\n");
    let feat = commit_file(&repo, "feat", &[base], "f.txt", b"feature side\n");
    set_branch(&repo, "feature", feat);
    repo.reset(
        &repo.find_object(base, None).unwrap(),
        git2::ResetType::Hard,
        None,
    )
    .unwrap();
    commit_file(&repo, "main change", &[base], "f.txt", b"main side\n");
    repo.checkout_head(Some(git2::build::CheckoutBuilder::new().force()))
        .unwrap();
    (dir, repo)
}

#[test]
fn a_fast_forward_answers_only_its_kind() {
    assert_eq!(
        serde_json::to_value(MergeBeginResult::FastForwarded).unwrap(),
        serde_json::json!({ "kind": "fast_forwarded" })
    );
}

#[test]
fn a_conflicted_merge_answers_only_its_kind() {
    assert_eq!(
        serde_json::to_value(MergeBeginResult::Conflicts).unwrap(),
        serde_json::json!({ "kind": "conflicts" })
    );
}

#[test]
fn a_staged_merge_answers_its_kind_and_its_message() {
    let ready = MergeBeginResult::Ready {
        message: "Merge branch 'topic'".to_owned(),
    };

    assert_eq!(
        serde_json::to_value(ready).unwrap(),
        serde_json::json!({ "kind": "ready", "message": "Merge branch 'topic'" })
    );
}

fn kind_of(outcome: &MergeBeginResult) -> &'static str {
    match outcome {
        MergeBeginResult::FastForwarded => "fast_forwarded",
        MergeBeginResult::Conflicts => "conflicts",
        MergeBeginResult::Ready { .. } => "ready",
    }
}

#[test]
fn merge_branch_begin_fast_forwards_without_editor() {
    let (dir, _repo) = ff_repo();
    let map = state_map_for(&dir);
    let outcome = merge_branch_begin_inner(&path_str(&dir), "feature", &map).unwrap();
    assert_eq!(kind_of(&outcome), "fast_forwarded");
    assert!(
        !merge_head_path(&dir).exists(),
        "fast-forward must not leave MERGE_HEAD"
    );
}

#[test]
fn merge_branch_begin_non_ff_clean_returns_ready_with_verbatim_message() {
    let (dir, _repo) = clean_divergent_repo();
    let map = state_map_for(&dir);
    let outcome = merge_branch_begin_inner(&path_str(&dir), "feature", &map).unwrap();
    assert_eq!(kind_of(&outcome), "ready");
    let message = match outcome {
        MergeBeginResult::Ready { message } => message,
        other => panic!("expected Ready, got {:?}", kind_of(&other)),
    };
    assert_eq!(
        message,
        read_merge_msg(&dir),
        "message must be MERGE_MSG verbatim"
    );
    assert!(
        message.starts_with("Merge branch 'feature'"),
        "got: {message:?}"
    );
    assert!(
        merge_head_path(&dir).exists(),
        "non-ff merge must set MERGE_HEAD"
    );
}

#[test]
fn merging_a_full_branch_ref_names_the_branch_as_a_user_types_it() {
    let (dir, _repo) = clean_divergent_repo();
    let map = state_map_for(&dir);

    merge_branch_begin_inner(&path_str(&dir), "refs/heads/feature", &map).unwrap();

    assert!(
        read_merge_msg(&dir).starts_with("Merge branch 'feature'"),
        "got: {:?}",
        read_merge_msg(&dir)
    );
}

#[test]
fn merging_a_branch_a_tag_of_its_name_shadows_merges_the_branch() {
    let (dir, repo) = clean_divergent_repo();
    let feature_tip = repo.refname_to_id("refs/heads/feature").unwrap();
    let main_tip = repo.head().unwrap().target().unwrap();
    repo.reference("refs/tags/feature", main_tip, false, "shadow")
        .unwrap();
    let map = state_map_for(&dir);

    merge_branch_begin_inner(&path_str(&dir), "refs/heads/feature", &map).unwrap();

    let merge_head = std::fs::read_to_string(merge_head_path(&dir)).unwrap();
    assert_eq!(merge_head.trim(), feature_tip.to_string());
}

#[test]
fn merging_a_branch_named_like_a_commit_id_merges_the_branch() {
    let (dir, repo) = clean_divergent_repo();
    let feature_tip = repo.refname_to_id("refs/heads/feature").unwrap();
    let base = repo
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .parent_id(0)
        .unwrap();
    let hex_branch = format!("refs/heads/{base}");
    repo.reference(&hex_branch, feature_tip, false, "hex name")
        .unwrap();
    let map = state_map_for(&dir);

    merge_branch_begin_inner(&path_str(&dir), &hex_branch, &map).unwrap();

    let merge_head = std::fs::read_to_string(merge_head_path(&dir)).ok();
    assert_eq!(
        merge_head.as_deref().map(str::trim),
        Some(feature_tip.to_string().as_str())
    );
}

#[test]
fn merging_a_branch_named_dash_merges_the_branch() {
    let (dir, repo) = clean_divergent_repo();
    let feature_tip = repo.refname_to_id("refs/heads/feature").unwrap();
    repo.reference("refs/heads/-", feature_tip, false, "dash name")
        .unwrap();
    let map = state_map_for(&dir);

    let begun = merge_branch_begin_inner(&path_str(&dir), "refs/heads/-", &map);

    let merge_head = std::fs::read_to_string(merge_head_path(&dir)).ok();
    assert!(begun.is_ok(), "got: {:?}", begun.err());
    assert_eq!(
        merge_head.as_deref().map(str::trim),
        Some(feature_tip.to_string().as_str())
    );
}

#[test]
fn merge_branch_begin_into_non_default_branch_has_into_suffix() {
    let (dir, repo) = clean_divergent_repo();
    // Re-point HEAD onto a non-default branch `devel` at the current tip.
    let head_oid = repo.head().unwrap().target().unwrap();
    set_branch(&repo, "devel", head_oid);
    repo.set_head("refs/heads/devel").unwrap();
    let map = state_map_for(&dir);
    let outcome = merge_branch_begin_inner(&path_str(&dir), "feature", &map).unwrap();
    let message = match outcome {
        MergeBeginResult::Ready { message } => message,
        other => panic!("expected Ready, got {:?}", kind_of(&other)),
    };
    assert!(
        message.contains("into devel"),
        "verbatim MERGE_MSG must carry the current-branch suffix; got: {message:?}"
    );
}

#[test]
fn merge_branch_begin_conflict_returns_conflicts_not_err() {
    let (dir, _repo) = conflict_divergent_repo();
    let map = state_map_for(&dir);
    let outcome = merge_branch_begin_inner(&path_str(&dir), "feature", &map).unwrap();
    assert_eq!(kind_of(&outcome), "conflicts");
    assert!(
        merge_head_path(&dir).exists(),
        "conflicted merge leaves MERGE_HEAD for the continue UI"
    );
}

#[test]
fn get_merge_message_returns_merge_msg_verbatim() {
    let (dir, _repo) = conflict_divergent_repo();
    // Start a conflicted merge so MERGE_MSG carries a `# Conflicts:` block.
    let _ = UserGit::in_dir(dir.path())
        .args(["merge", "--no-commit", "feature"])
        .output()
        .unwrap();
    let raw = read_merge_msg(&dir);
    assert!(
        raw.contains("# Conflicts:"),
        "setup precondition: conflicted MERGE_MSG should carry the comment block; got: {raw:?}"
    );
    let map = state_map_for(&dir);
    let got = get_merge_message_inner(&path_str(&dir), &map).unwrap();
    assert_eq!(
        got,
        Some(raw),
        "get_merge_message returns MERGE_MSG verbatim, including # Conflicts: lines"
    );
}

#[test]
fn merge_continue_strips_conflict_comment_block_from_commit_body() {
    let (dir, repo) = conflict_divergent_repo();
    let map = state_map_for(&dir);
    // Begin the conflicted merge so MERGE_HEAD + `# Conflicts:` MERGE_MSG exist.
    let outcome = merge_branch_begin_inner(&path_str(&dir), "feature", &map).unwrap();
    assert_eq!(kind_of(&outcome), "conflicts");
    // Resolve the conflict by staging a fixed version of the file.
    let blob = repo.blob(b"resolved\n").unwrap();
    let mut index = repo.index().unwrap();
    index
        .add(&git2::IndexEntry {
            ctime: git2::IndexTime::new(0, 0),
            mtime: git2::IndexTime::new(0, 0),
            dev: 0,
            ino: 0,
            mode: 0o100_644,
            uid: 0,
            gid: 0,
            file_size: 0,
            id: blob,
            flags: 0,
            flags_extended: 0,
            path: b"f.txt".to_vec(),
        })
        .unwrap();
    index.write().unwrap();

    // The default MERGE_MSG carries the `# Conflicts:` block; finish with it.
    let raw_msg = read_merge_msg(&dir);
    assert!(
        raw_msg.contains("# Conflicts:"),
        "precondition: {raw_msg:?}"
    );
    merge_continue_inner(&path_str(&dir), Some(&raw_msg), &map).unwrap();

    // HEAD body must NOT contain any `#`-leading line (--cleanup=strip).
    let head_msg = repo
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .message()
        .unwrap()
        .to_string();
    assert!(
        !head_msg.lines().any(|l| l.starts_with('#')),
        "commit body must not leak the # Conflicts: block; got: {head_msg:?}"
    );
    assert!(
        !merge_head_path(&dir).exists(),
        "git commit -m clears MERGE_HEAD"
    );
}
