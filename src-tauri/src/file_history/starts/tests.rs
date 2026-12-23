use super::*;
use git2::{Oid, Repository};
use trunk_git::index_entry::index_entry;
use trunk_git::test_repo::{
    by, commit_files_as, fixture, head_commit, merging_into_a_rename, stage_move,
};

fn file_start(commit: Oid, path: &str) -> FileStart {
    FileStart {
        commit: commit.into(),
        path: path.to_owned(),
        path_bytes: None,
        change: None,
    }
}

/// The start at `commit` that lists `change`, for a file a commit shows.
fn start_listing(commit: Oid, path: &str, change: Oid) -> FileStart {
    FileStart {
        change: Some(change.into()),
        ..file_start(commit, path)
    }
}

async fn history_starts(dir: &Path, shown: ShownFile, path: &[u8]) -> Vec<FileStart> {
    let below = below(dir, shown, path).unwrap();
    file_starts(dir, below).await.unwrap()
}

fn committed(repo: &Repository, text: &str) -> Oid {
    commit_files_as(repo, &[("a.txt", Some(text))], &by("Mia", 100), "One");
    head_commit(repo)
}

/// Commits `files` one second after HEAD and returns the commit.
fn next(repo: &Repository, files: &[(&str, Option<&str>)]) -> Oid {
    let after = repo.head().ok().map_or(100, |head| {
        head.peel_to_commit().unwrap().time().seconds() + 1
    });
    commit_files_as(repo, files, &by("Mia", after), "Next");
    head_commit(repo)
}

fn write(dir: &Path, path: &str, text: &str) {
    std::fs::write(dir.join(path), text).unwrap();
}

#[tokio::test]
async fn reads_a_commits_file_from_that_commit() {
    let (dir, repo) = fixture();
    let head = committed(&repo, "a\n");

    assert_eq!(
        history_starts(dir.path(), ShownFile::Head, b"a.txt").await,
        [file_start(head, "a.txt")]
    );
}

#[tokio::test]
async fn reads_a_staged_rename_from_the_path_it_left() {
    let (dir, repo) = fixture();
    commit_files_as(
        &repo,
        &[("old.txt", Some("1\n2\n3\n4\n5\n"))],
        &by("Mia", 100),
        "One",
    );
    let head = head_commit(&repo);
    stage_move(&repo, "old.txt", "new.txt");

    assert_eq!(
        history_starts(dir.path(), ShownFile::WorkingTree, b"new.txt").await,
        [file_start(head, "old.txt")]
    );
}

#[tokio::test]
async fn reads_a_file_removed_from_the_index_from_the_commit_it_left() {
    let (dir, repo) = fixture();
    let head = committed(&repo, "a\n");
    let mut index = repo.index().unwrap();
    index.remove_path(Path::new("a.txt")).unwrap();
    index.write().unwrap();

    assert_eq!(
        history_starts(dir.path(), ShownFile::WorkingTree, b"a.txt").await,
        [file_start(head, "a.txt")]
    );
}

#[tokio::test]
async fn reads_a_file_deleted_from_the_working_tree_from_the_commit_it_left() {
    let (dir, repo) = fixture();
    let head = committed(&repo, "a\n");
    std::fs::remove_file(dir.path().join("a.txt")).unwrap();

    assert_eq!(
        history_starts(dir.path(), ShownFile::WorkingTree, b"a.txt").await,
        [file_start(head, "a.txt")]
    );
}

// Git names a path by its bytes, which only a Unix argument list carries.
#[cfg(unix)]
#[tokio::test]
async fn reads_a_staged_rename_from_a_path_that_is_not_utf8() {
    let (dir, repo) = fixture();
    let blob = repo.blob(b"a\n").unwrap();
    let mut index = repo.index().unwrap();
    index
        .add(&index_entry(b"caf\xe9.txt", blob, 0o100_644))
        .unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let commit = repo
        .commit(
            Some("HEAD"),
            &by("Mia", 100),
            &by("Mia", 100),
            "One",
            &tree,
            &[],
        )
        .unwrap();
    index.clear().unwrap();
    index
        .add(&index_entry(b"cafe.txt", blob, 0o100_644))
        .unwrap();
    index.write().unwrap();

    assert_eq!(
        history_starts(dir.path(), ShownFile::Index, b"cafe.txt").await,
        [FileStart {
            commit: commit.into(),
            path: "caf\\xe9.txt".to_owned(),
            path_bytes: Some(b"caf\xe9.txt".to_vec()),
            change: None,
        }]
    );
}

#[tokio::test]
async fn reads_a_binary_file_from_the_commit_it_sits_on() {
    let (dir, repo) = fixture();
    let head = committed(&repo, "a\0b\n");

    assert_eq!(
        history_starts(dir.path(), ShownFile::Head, b"a.txt").await,
        [file_start(head, "a.txt")]
    );
}

#[tokio::test]
async fn reads_each_side_of_a_merge_from_its_own_path() {
    let (dir, repo) = fixture();
    let (ours, theirs) = merging_into_a_rename(&repo);

    assert_eq!(
        history_starts(dir.path(), ShownFile::Index, b"g").await,
        [file_start(ours, "g"), file_start(theirs, "f")]
    );
}

#[tokio::test]
async fn reads_nothing_for_a_file_never_committed() {
    let (dir, repo) = fixture();
    committed(&repo, "a\n");
    write(dir.path(), "new.txt", "x\n");

    assert_eq!(
        history_starts(dir.path(), ShownFile::WorkingTree, b"new.txt").await,
        []
    );
}

#[tokio::test]
async fn reads_an_older_commits_file_from_head() {
    let (dir, repo) = fixture();
    let shown = next(&repo, &[("a.txt", Some("a\n"))]);
    next(&repo, &[("a.txt", Some("b\n"))]);
    let head = next(&repo, &[("other.txt", Some("x\n"))]);

    assert_eq!(
        history_starts(dir.path(), ShownFile::Commit(shown), b"a.txt").await,
        [start_listing(head, "a.txt", shown)]
    );
}

#[tokio::test]
async fn names_the_newest_change_below_a_commit_that_left_the_file_alone() {
    let (dir, repo) = fixture();
    let change = next(&repo, &[("a.txt", Some("a\n"))]);
    let shown = next(&repo, &[("other.txt", Some("x\n"))]);

    assert_eq!(
        history_starts(dir.path(), ShownFile::Commit(shown), b"a.txt").await,
        [start_listing(shown, "a.txt", change)]
    );
}

#[tokio::test]
async fn reads_a_file_renamed_since_from_the_path_head_holds() {
    let (dir, repo) = fixture();
    let text = "1\n2\n3\n4\n5\n";
    let shown = next(&repo, &[("old.txt", Some(text))]);
    let head = next(&repo, &[("old.txt", None), ("new.txt", Some(text))]);

    assert_eq!(
        history_starts(dir.path(), ShownFile::Commit(shown), b"old.txt").await,
        [start_listing(head, "new.txt", shown)]
    );
}

#[tokio::test]
async fn reads_a_deleted_file_from_head_with_the_commit_that_deleted_it() {
    let (dir, repo) = fixture();
    next(&repo, &[("a.txt", Some("a\n"))]);
    let deletion = next(&repo, &[("a.txt", None)]);
    let head = next(&repo, &[("other.txt", Some("x\n"))]);

    assert_eq!(
        history_starts(dir.path(), ShownFile::Commit(deletion), b"a.txt").await,
        [start_listing(head, "a.txt", deletion)]
    );
}

#[tokio::test]
async fn reads_a_commit_head_does_not_reach_from_that_commit() {
    let (dir, repo) = fixture();
    let base = next(&repo, &[("a.txt", Some("a\n"))]);
    let aside = next(&repo, &[("a.txt", Some("aside\n"))]);
    repo.reset(
        repo.find_commit(base).unwrap().as_object(),
        git2::ResetType::Hard,
        None,
    )
    .unwrap();
    next(&repo, &[("a.txt", Some("b\n"))]);

    assert_eq!(
        history_starts(dir.path(), ShownFile::Commit(aside), b"a.txt").await,
        [start_listing(aside, "a.txt", aside)]
    );
}

#[tokio::test]
async fn refuses_a_path_inside_gits_own_directory() {
    let (dir, repo) = fixture();
    committed(&repo, "a\n");

    assert_eq!(
        below(dir.path(), ShownFile::Head, b".git/config")
            .unwrap_err()
            .code,
        Code::InvalidPath
    );
}
