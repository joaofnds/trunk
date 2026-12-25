use super::*;
use crate::anchor::{FileLines, Source};
use crate::test_history::missing_commit;
use git2::{Oid, Repository, Signature};
use tempfile::TempDir;
use trunk_git::test_repo::{commit_files, delete_loose_object, head_commit};

fn sig() -> Signature<'static> {
    Signature::new("Test", "test@example.com", &git2::Time::new(0, 0)).unwrap()
}

fn commit(repo: &Repository, message: &str, parents: &[Oid]) -> Oid {
    let tree_oid = repo.treebuilder(None).unwrap().write().unwrap();
    let tree = repo.find_tree(tree_oid).unwrap();
    let parent_commits: Vec<_> = parents
        .iter()
        .map(|oid| repo.find_commit(*oid).unwrap())
        .collect();
    let parent_refs: Vec<&git2::Commit> = parent_commits.iter().collect();
    let s = sig();
    repo.commit(None, &s, &s, message, &tree, &parent_refs)
        .unwrap()
}

struct FileRepo {
    _dir: TempDir,
    repo: Repository,
    root: Oid,
    with_file: Oid,
}

fn commit_with_file(
    repo: &Repository,
    message: &str,
    parents: &[Oid],
    path: &str,
    content: &str,
) -> Oid {
    let blob_oid = repo.blob(content.as_bytes()).unwrap();
    let mut builder = repo.treebuilder(None).unwrap();
    builder
        .insert(path, blob_oid, git2::FileMode::Blob.into())
        .unwrap();
    let tree = repo.find_tree(builder.write().unwrap()).unwrap();
    let parent_commits: Vec<_> = parents
        .iter()
        .map(|oid| repo.find_commit(*oid).unwrap())
        .collect();
    let parent_refs: Vec<&git2::Commit> = parent_commits.iter().collect();
    let s = sig();
    repo.commit(None, &s, &s, message, &tree, &parent_refs)
        .unwrap()
}

fn make_file_repo() -> FileRepo {
    let dir = TempDir::new().unwrap();
    let repo = Repository::init(dir.path()).unwrap();
    let root = commit(&repo, "A (root, no files)", &[]);
    let with_file = commit_with_file(
        &repo,
        "B (adds foo.rs)",
        &[root],
        "foo.rs",
        "line one\nline two\nline three\n",
    );
    FileRepo {
        _dir: dir,
        repo,
        root,
        with_file,
    }
}

fn line_comment(
    id: &str,
    commit: Oid,
    file_path: &str,
    side: Side,
    start_line: u32,
    end_line: u32,
) -> (ThreadId, Target) {
    let anchor = Anchor {
        commit_oid: commit.into(),
        lines: FileLines {
            file_path: file_path.to_string(),
            source: Source::Diff,
            side,
            start_line,
            end_line,
        },
    };

    (
        ThreadId::from(id),
        Target::Diff {
            anchor,
            scope: Scope::Lines,
        },
    )
}

fn commit_comment(id: &str, commit: Oid) -> (ThreadId, Target) {
    (ThreadId::from(id), Target::Commit(commit.into()))
}

fn find(resolutions: &[CommentResolution], id: &str) -> CommentResolution {
    resolutions
        .iter()
        .find(|r| r.id.as_str() == id)
        .cloned()
        .unwrap_or_else(|| panic!("no resolution for id {id}"))
}

#[test]
fn resolve_all_returns_one_resolution_per_comment() {
    let t = make_file_repo();
    let b = t.with_file;
    let comments = vec![
        line_comment("ok", b, "foo.rs", Side::New, 1, 3),
        line_comment("commit-gone", missing_commit(), "foo.rs", Side::New, 1, 1),
        line_comment("file-gone", b, "missing.rs", Side::New, 1, 1),
        line_comment("line-oob", b, "foo.rs", Side::New, 1, 99),
        commit_comment("commit-level", b),
    ];

    let given = comments.len();

    let out = resolve_all(comments, &t.repo);

    assert_eq!(
        out.len(),
        given,
        "resolve_all returns exactly one resolution per input comment"
    );
}

#[test]
fn a_comment_on_a_whole_file_stands_once_the_file_is_shorter_than_it_was() {
    let t = make_file_repo();
    let (id, spanned) = line_comment("whole", t.with_file, "foo.rs", Side::New, 1, 99);
    let whole = Target::Diff {
        anchor: spanned.anchor().unwrap().clone(),
        scope: Scope::WholeFile,
    };

    let out = resolve_all([(id, whole)], &t.repo);

    assert_eq!(find(&out, "whole").reason, None);
}

#[test]
fn resolve_all_classifies_resolvable_line_anchor() {
    let t = make_file_repo();
    let b = t.with_file;
    let comments = vec![line_comment("ok", b, "foo.rs", Side::New, 1, 3)];

    let out = resolve_all(comments, &t.repo);

    assert_eq!(
        find(&out, "ok"),
        CommentResolution {
            id: ThreadId::from("ok"),
            resolvable: true,
            reason: None,
        }
    );
}

#[test]
fn resolve_all_classifies_unknown_commit_as_commit_gone() {
    let t = make_file_repo();
    let gone = missing_commit();
    let comments = vec![line_comment("g", gone, "foo.rs", Side::New, 1, 1)];

    let out = resolve_all(comments, &t.repo);

    assert_eq!(find(&out, "g").reason, Some(OrphanReason::CommitGone));
    assert!(!find(&out, "g").resolvable);
}

#[test]
fn resolve_all_classifies_missing_file_as_file_gone() {
    let t = make_file_repo();
    let b = t.with_file;
    let comments = vec![line_comment("f", b, "missing.rs", Side::New, 1, 1)];

    let out = resolve_all(comments, &t.repo);

    assert_eq!(find(&out, "f").reason, Some(OrphanReason::FileGone));
}

#[test]
fn resolve_all_classifies_old_side_on_root_commit_as_file_gone() {
    let t = make_file_repo();
    let root = t.root;
    let comments = vec![line_comment("r", root, "foo.rs", Side::Old, 1, 1)];

    let out = resolve_all(comments, &t.repo);

    assert_eq!(find(&out, "r").reason, Some(OrphanReason::FileGone));
}

#[test]
fn resolve_all_reads_old_side_from_parent_tree() {
    let t = make_file_repo();
    let b = t.with_file;
    let comments = vec![line_comment("old", b, "foo.rs", Side::Old, 1, 1)];

    let out = resolve_all(comments, &t.repo);

    assert_eq!(
        find(&out, "old").reason,
        Some(OrphanReason::FileGone),
        "Old side reads the parent tree (root A has no foo.rs)"
    );
}

#[test]
fn resolve_all_tells_code_that_will_not_read_from_a_file_that_is_gone() {
    let t = make_file_repo();
    let blob = t
        .repo
        .find_commit(t.with_file)
        .unwrap()
        .tree()
        .unwrap()
        .get_name("foo.rs")
        .unwrap()
        .id();
    delete_loose_object(&t.repo, blob);
    let repo = Repository::open(t.repo.path()).unwrap();
    let comments = vec![line_comment("u", t.with_file, "foo.rs", Side::New, 1, 1)];

    let out = resolve_all(comments, &repo);

    assert_eq!(find(&out, "u").reason, Some(OrphanReason::Unreadable));
}

#[test]
fn resolve_all_tells_a_folder_that_will_not_read_from_a_file_that_is_gone() {
    let dir = TempDir::new().unwrap();
    let repo = Repository::init(dir.path()).unwrap();
    std::fs::create_dir(dir.path().join("docs")).unwrap();
    commit_files(&repo, &[("docs/guide.md", Some("one\n"))]);
    let tree = repo.head().unwrap().peel_to_tree().unwrap();
    delete_loose_object(&repo, tree.get_name("docs").unwrap().id());
    let reopened = Repository::open(dir.path()).unwrap();
    let head = head_commit(&reopened);
    let comments = vec![line_comment("u", head, "docs/guide.md", Side::New, 1, 1)];

    let out = resolve_all(comments, &reopened);

    assert_eq!(find(&out, "u").reason, Some(OrphanReason::Unreadable));
}

#[test]
fn resolve_all_treats_last_line_as_in_range() {
    let t = make_file_repo();
    let b = t.with_file;
    let comments = vec![
        line_comment("last", b, "foo.rs", Side::New, 3, 3),
        line_comment("past", b, "foo.rs", Side::New, 4, 4),
    ];

    let out = resolve_all(comments, &t.repo);

    assert!(
        find(&out, "last").resolvable,
        "end_line == line count is in range"
    );
    assert_eq!(
        find(&out, "past").reason,
        Some(OrphanReason::LineOutOfRange),
        "end_line == line count + 1 is out of range"
    );
}

#[test]
fn resolve_all_rejects_inverted_line_range() {
    let t = make_file_repo();
    let b = t.with_file;
    let comments = vec![line_comment("inverted", b, "foo.rs", Side::New, 3, 2)];

    let out = resolve_all(comments, &t.repo);

    assert_eq!(
        find(&out, "inverted").reason,
        Some(OrphanReason::LineOutOfRange)
    );
    assert!(!find(&out, "inverted").resolvable);
}

#[test]
fn resolve_all_classifies_commit_level_comment_by_commit_existence() {
    let t = make_file_repo();
    let b = t.with_file;
    let gone = missing_commit();
    let comments = vec![commit_comment("present", b), commit_comment("absent", gone)];

    let out = resolve_all(comments, &t.repo);

    assert!(
        find(&out, "present").resolvable,
        "a commit-level comment on an existing commit resolves"
    );
    assert_eq!(
        find(&out, "absent").reason,
        Some(OrphanReason::CommitGone),
        "a commit-level comment on a missing commit is CommitGone"
    );
}
