mod remote_branches;

use std::path::Path;

use git2::{BranchType, Oid, Repository, Signature, StashFlags};
use tempfile::TempDir;

use super::{Head, LocalBranch, RemoteTrackingBranch, Stash, Tag, list};

const COMMITTED_AT: i64 = 1_700_000_000;

fn signature() -> Signature<'static> {
    Signature::new(
        "Fixture",
        "fixture@example.invalid",
        &git2::Time::new(COMMITTED_AT, 0),
    )
    .unwrap()
}

fn commit_file(repo: &Repository, name: &str, contents: &str) -> Oid {
    std::fs::write(repo.workdir().unwrap().join(name), contents).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(name)).unwrap();
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let parent = repo.head().ok().and_then(|head| head.peel_to_commit().ok());
    let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();

    repo.commit(
        Some("HEAD"),
        &signature(),
        &signature(),
        name,
        &tree,
        &parents,
    )
    .unwrap()
}

fn tag_annotated(repo: &Repository, name: &str, commit: Oid) {
    let target = repo.find_object(commit, None).unwrap();
    repo.tag(name, &target, &signature(), "annotated", false)
        .unwrap();
}

fn tag_tree_of(repo: &Repository, name: &str, commit: Oid) {
    let tree = repo.find_commit(commit).unwrap().tree().unwrap();
    repo.tag_lightweight(name, tree.as_object(), false).unwrap();
}

/// Writes refs straight into `packed-refs`, so their names can hold bytes that are
/// not UTF-8, which neither git2's API nor a macOS file name accepts.
fn pack_refs(repo: &Repository, names: &[&[u8]], target: Oid) {
    let mut lines = Vec::new();
    for name in names {
        lines.extend_from_slice(format!("{target} ").as_bytes());
        lines.extend_from_slice(name);
        lines.push(b'\n');
    }
    std::fs::write(repo.path().join("packed-refs"), lines).unwrap();
}

fn fixture() -> (TempDir, Repository) {
    let dir = TempDir::new().unwrap();
    let repo = Repository::init(dir.path()).unwrap();
    repo.set_head("refs/heads/main").unwrap();

    (dir, repo)
}

#[test]
fn lists_local_branches_with_the_checked_out_one_marked() {
    let (_dir, mut repo) = fixture();
    let tip = commit_file(&repo, "a", "1");
    repo.branch("feature", &repo.find_commit(tip).unwrap(), false)
        .unwrap();

    let refs = list(&mut repo).unwrap();

    let branch = |name: &str, is_head| LocalBranch {
        name: name.to_owned(),
        is_head,
        upstream: None,
        tip: Some(tip.to_string()),
        ahead: 0,
        behind: 0,
        last_commit_timestamp: COMMITTED_AT,
    };
    assert_eq!(refs.local, [branch("feature", false), branch("main", true)]);
}

#[test]
fn a_new_repositorys_head_is_its_branch_with_no_commit_yet() {
    let (_dir, mut repo) = fixture();

    let refs = list(&mut repo).unwrap();

    assert_eq!(refs.head, Head::Branch("main".to_owned()));
}

#[test]
fn a_head_on_a_bare_commit_is_detached() {
    let (_dir, mut repo) = fixture();
    let tip = commit_file(&repo, "a", "1");
    repo.set_head_detached(tip).unwrap();

    let refs = list(&mut repo).unwrap();

    assert_eq!(refs.head, Head::Detached);
}

#[test]
fn a_branch_names_its_upstream_and_counts_the_commits_it_is_ahead_and_behind() {
    let (_dir, mut repo) = fixture();
    let base = commit_file(&repo, "a", "1");
    repo.remote("origin", "https://example.invalid/repo.git")
        .unwrap();
    repo.reference("refs/remotes/origin/main", base, false, "fixture")
        .unwrap();
    repo.find_branch("main", BranchType::Local)
        .unwrap()
        .set_upstream(Some("origin/main"))
        .unwrap();
    commit_file(&repo, "b", "2");
    commit_file(&repo, "c", "3");

    let refs = list(&mut repo).unwrap();

    let main = &refs.local[0];
    assert_eq!(
        (main.upstream.as_deref(), main.ahead, main.behind),
        (Some("origin/main"), 2, 0)
    );
}

#[test]
fn lists_remote_tracking_branches_under_their_remote_without_its_head_alias() {
    let (_dir, mut repo) = fixture();
    let tip = commit_file(&repo, "a", "1");
    repo.remote("origin", "https://example.invalid/repo.git")
        .unwrap();
    repo.reference("refs/remotes/origin/main", tip, false, "fixture")
        .unwrap();
    repo.reference_symbolic(
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
        false,
        "fixture",
    )
    .unwrap();

    let refs = list(&mut repo).unwrap();

    assert_eq!(
        refs.remote,
        [RemoteTrackingBranch {
            name: "origin/main".to_owned(),
            remote: Some("origin".to_owned()),
            tip: Some(tip.to_string()),
        }]
    );
}

#[test]
fn lists_tags_at_the_commit_they_peel_to() {
    let (_dir, mut repo) = fixture();
    let tip = commit_file(&repo, "a", "1");
    tag_annotated(&repo, "v1", tip);

    let refs = list(&mut repo).unwrap();

    assert_eq!(
        refs.tags,
        [Tag {
            name: "refs/tags/v1".to_owned(),
            short_name: "v1".to_owned(),
            tip: Some(tip.to_string()),
        }]
    );
}

#[test]
fn lists_a_tag_of_a_tree_with_no_commit_to_open() {
    let (_dir, mut repo) = fixture();
    let tip = commit_file(&repo, "a", "1");
    tag_tree_of(&repo, "tree", tip);

    let refs = list(&mut repo).unwrap();

    assert_eq!(refs.tags[0].tip, None);
}

#[test]
fn lists_stashes_newest_first_with_the_commit_each_was_made_on() {
    let (_dir, mut repo) = fixture();
    let base = commit_file(&repo, "a", "1");
    std::fs::write(repo.workdir().unwrap().join("a"), "2").unwrap();
    let older = repo
        .stash_save(&signature(), "older", Some(StashFlags::DEFAULT))
        .unwrap();
    std::fs::write(repo.workdir().unwrap().join("a"), "3").unwrap();
    let newer = repo
        .stash_save(&signature(), "newer", Some(StashFlags::DEFAULT))
        .unwrap();

    let refs = list(&mut repo).unwrap();

    let stash = |index, message: &str, oid: Oid| Stash {
        index,
        message: message.to_owned(),
        oid: oid.into(),
        parent_oid: Some(base.into()),
    };
    assert_eq!(
        refs.stashes,
        [
            stash(0, "On main: newer", newer),
            stash(1, "On main: older", older),
        ]
    );
}

const LOSSY: &str = "caf\u{FFFD}";

#[test]
fn a_branch_whose_name_is_not_utf8_is_listed_with_the_bad_bytes_replaced() {
    let (_dir, mut repo) = fixture();
    let tip = commit_file(&repo, "a", "1");
    pack_refs(&repo, &[b"refs/heads/caf\xe9"], tip);

    let refs = list(&mut repo).unwrap();

    let mut names: Vec<&str> = refs
        .local
        .iter()
        .map(|branch| branch.name.as_str())
        .collect();
    names.sort_unstable();
    assert_eq!(names, [LOSSY, "main"]);
}

#[test]
fn a_remote_tracking_branch_whose_name_is_not_utf8_is_listed_with_the_bad_bytes_replaced() {
    let (_dir, mut repo) = fixture();
    let tip = commit_file(&repo, "a", "1");
    pack_refs(&repo, &[b"refs/remotes/origin/caf\xe9"], tip);

    let refs = list(&mut repo).unwrap();

    let names: Vec<&str> = refs
        .remote
        .iter()
        .map(|branch| branch.name.as_str())
        .collect();
    assert_eq!(names, [format!("origin/{LOSSY}")]);
}

#[test]
fn a_tag_whose_name_is_not_utf8_is_listed_with_the_bad_bytes_replaced() {
    let (_dir, mut repo) = fixture();
    let tip = commit_file(&repo, "a", "1");
    pack_refs(&repo, &[b"refs/tags/caf\xe9"], tip);

    let refs = list(&mut repo).unwrap();

    assert_eq!(
        (refs.tags[0].name.as_str(), refs.tags[0].short_name.as_str()),
        (format!("refs/tags/{LOSSY}").as_str(), LOSSY)
    );
}

#[test]
fn an_upstream_whose_name_is_not_utf8_is_named_with_the_bad_bytes_replaced() {
    let (_dir, mut repo) = fixture();
    let tip = commit_file(&repo, "a", "1");
    pack_refs(&repo, &[b"refs/remotes/origin/caf\xe9"], tip);
    repo.remote("origin", "https://example.invalid/repo.git")
        .unwrap();
    let config = repo.path().join("config");
    let mut contents = std::fs::read(&config).unwrap();
    contents
        .extend_from_slice(b"[branch \"main\"]\n\tremote = origin\n\tmerge = refs/heads/caf\xe9\n");
    std::fs::write(&config, contents).unwrap();

    let refs = list(&mut repo).unwrap();

    assert_eq!(refs.local[0].upstream, Some(format!("origin/{LOSSY}")));
}

#[test]
fn of_two_branches_whose_names_differ_only_in_bytes_that_are_not_utf8_one_is_head() {
    let (_dir, mut repo) = fixture();
    let tip = commit_file(&repo, "a", "1");
    pack_refs(&repo, &[b"refs/heads/caf\xe8", b"refs/heads/caf\xe9"], tip);
    std::fs::write(repo.path().join("HEAD"), b"ref: refs/heads/caf\xe9\n").unwrap();

    let refs = list(&mut repo).unwrap();

    assert_eq!(refs.local.iter().filter(|branch| branch.is_head).count(), 1);
}
