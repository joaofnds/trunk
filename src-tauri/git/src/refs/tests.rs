mod ahead_behind;
mod commits;
mod remote_branches;

use git2::{Oid, StashFlags};

use super::{AheadBehindMemo, Head, LocalBranch, RemoteTrackingBranch, Stash, Tag, list};
use crate::remote_name::RemoteName;
use crate::test_repo::{add_to_config, pack_refs};
use commits::{commit_file, fixture_on_main, signature, tag_annotated, tag_tree_of};

const COMMITTED_AT: i64 = 1_700_000_000;

#[test]
fn lists_local_branches_with_the_checked_out_one_marked() {
    let (_dir, mut repo) = fixture_on_main();
    let tip = commit_file(&repo, "a", "1");
    repo.branch("feature", &repo.find_commit(tip).unwrap(), false)
        .unwrap();

    let refs = list(&mut repo, &AheadBehindMemo::default()).unwrap();

    let branch = |name: &str, is_head| LocalBranch {
        name: name.parse().unwrap(),
        is_head,
        upstream: None,
        tip: Some(tip.into()),
        ahead: 0,
        behind: 0,
        last_commit_timestamp: COMMITTED_AT,
    };
    assert_eq!(refs.local, [branch("feature", false), branch("main", true)]);
}

#[test]
fn a_new_repositorys_head_is_its_branch_with_no_commit_yet() {
    let (_dir, mut repo) = fixture_on_main();

    let refs = list(&mut repo, &AheadBehindMemo::default()).unwrap();

    assert_eq!(refs.head, Head::Branch("main".parse().unwrap()));
}

#[test]
fn a_head_on_a_bare_commit_is_detached() {
    let (_dir, mut repo) = fixture_on_main();
    let tip = commit_file(&repo, "a", "1");
    repo.set_head_detached(tip).unwrap();

    let refs = list(&mut repo, &AheadBehindMemo::default()).unwrap();

    assert_eq!(refs.head, Head::Detached(tip.into()));
}

#[test]
fn a_head_that_names_a_ref_other_than_a_branch_is_outside_the_branches() {
    let (_dir, mut repo) = fixture_on_main();
    let tip = commit_file(&repo, "a", "1");
    repo.reference("refs/review/one", tip, false, "").unwrap();
    repo.reference_symbolic("HEAD", "refs/review/one", true, "")
        .unwrap();

    let refs = list(&mut repo, &AheadBehindMemo::default()).unwrap();

    assert_eq!(refs.head, Head::OutsideBranches);
}

#[test]
fn lists_remote_tracking_branches_under_their_remote_without_its_head_alias() {
    let (_dir, mut repo) = fixture_on_main();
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

    let refs = list(&mut repo, &AheadBehindMemo::default()).unwrap();

    assert_eq!(
        refs.remote,
        [RemoteTrackingBranch {
            name: "origin/main".to_owned(),
            remote: Some(RemoteName("origin".to_owned())),
            tip: Some(tip.into()),
        }]
    );
}

#[test]
fn lists_tags_at_the_commit_they_peel_to() {
    let (_dir, mut repo) = fixture_on_main();
    let tip = commit_file(&repo, "a", "1");
    tag_annotated(&repo, "v1", tip);

    let refs = list(&mut repo, &AheadBehindMemo::default()).unwrap();

    assert_eq!(
        refs.tags,
        [Tag {
            name: "refs/tags/v1".to_owned(),
            short_name: "v1".to_owned(),
            tip: Some(tip.into()),
        }]
    );
}

#[test]
fn lists_a_tag_of_a_tree_with_no_commit_to_open() {
    let (_dir, mut repo) = fixture_on_main();
    let tip = commit_file(&repo, "a", "1");
    tag_tree_of(&repo, "tree", tip);

    let refs = list(&mut repo, &AheadBehindMemo::default()).unwrap();

    assert_eq!(refs.tags[0].tip, None);
}

#[test]
fn lists_stashes_newest_first_with_the_commit_each_was_made_on() {
    let (_dir, mut repo) = fixture_on_main();
    let base = commit_file(&repo, "a", "1");
    std::fs::write(repo.workdir().unwrap().join("a"), "2").unwrap();
    let older = repo
        .stash_save(&signature(), "older", Some(StashFlags::DEFAULT))
        .unwrap();
    std::fs::write(repo.workdir().unwrap().join("a"), "3").unwrap();
    let newer = repo
        .stash_save(&signature(), "newer", Some(StashFlags::DEFAULT))
        .unwrap();

    let refs = list(&mut repo, &AheadBehindMemo::default()).unwrap();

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
    let (_dir, mut repo) = fixture_on_main();
    let tip = commit_file(&repo, "a", "1");
    pack_refs(&repo, &[b"refs/heads/caf\xe9"], tip);

    let refs = list(&mut repo, &AheadBehindMemo::default()).unwrap();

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
    let (_dir, mut repo) = fixture_on_main();
    let tip = commit_file(&repo, "a", "1");
    pack_refs(&repo, &[b"refs/remotes/origin/caf\xe9"], tip);

    let refs = list(&mut repo, &AheadBehindMemo::default()).unwrap();

    let names: Vec<&str> = refs
        .remote
        .iter()
        .map(|branch| branch.name.as_str())
        .collect();
    assert_eq!(names, [format!("origin/{LOSSY}")]);
}

#[test]
fn a_tag_whose_name_is_not_utf8_is_listed_with_the_bad_bytes_replaced() {
    let (_dir, mut repo) = fixture_on_main();
    let tip = commit_file(&repo, "a", "1");
    pack_refs(&repo, &[b"refs/tags/caf\xe9"], tip);

    let refs = list(&mut repo, &AheadBehindMemo::default()).unwrap();

    assert_eq!(
        (refs.tags[0].name.as_str(), refs.tags[0].short_name.as_str()),
        (format!("refs/tags/{LOSSY}").as_str(), LOSSY)
    );
}

#[test]
fn an_upstream_whose_name_is_not_utf8_is_named_with_the_bad_bytes_replaced() {
    let (_dir, mut repo) = fixture_on_main();
    let tip = commit_file(&repo, "a", "1");
    pack_refs(&repo, &[b"refs/remotes/origin/caf\xe9"], tip);
    repo.remote("origin", "https://example.invalid/repo.git")
        .unwrap();
    add_to_config(
        &repo,
        b"[branch \"main\"]\n\tremote = origin\n\tmerge = refs/heads/caf\xe9\n",
    );

    let refs = list(&mut repo, &AheadBehindMemo::default()).unwrap();

    assert_eq!(refs.local[0].upstream, Some(format!("origin/{LOSSY}")));
}

#[test]
fn of_two_branches_whose_names_differ_only_in_bytes_that_are_not_utf8_one_is_head() {
    let (_dir, mut repo) = fixture_on_main();
    let tip = commit_file(&repo, "a", "1");
    pack_refs(&repo, &[b"refs/heads/caf\xe8", b"refs/heads/caf\xe9"], tip);
    std::fs::write(repo.path().join("HEAD"), b"ref: refs/heads/caf\xe9\n").unwrap();

    let refs = list(&mut repo, &AheadBehindMemo::default()).unwrap();

    assert_eq!(refs.local.iter().filter(|branch| branch.is_head).count(), 1);
}
