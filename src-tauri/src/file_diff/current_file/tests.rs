use super::*;
use std::fs;
use std::sync::Arc;
use tempfile::TempDir;
use trunk_git::error::Code;

/// A repo tracking one file, since a current-file view refuses anything the
/// index does not hold.
fn repo_with_file(path: &str, content: &str) -> (TempDir, git2::Repository) {
    let dir = TempDir::new().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();
    let file = dir.path().join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, content).unwrap();
    {
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new(path)).unwrap();
        index.write().unwrap();
    }
    (dir, repo)
}

fn contents(fd: &FileDiff) -> Vec<&str> {
    fd.hunks
        .iter()
        .flat_map(|h| h.lines.iter())
        .map(|l| l.content.as_str())
        .collect()
}

#[test]
fn reuses_the_last_current_source_for_the_same_path_and_bytes() {
    let (_dir, repo) = repo_with_file("main.rs", "let total = 1;\n");
    let cache = CurrentSourceCache::default();

    let first = cache.current_file_diff(&repo, "main.rs").unwrap();
    let second = cache.current_file_diff(&repo, "main.rs").unwrap();

    assert!(std::sync::Arc::ptr_eq(&first, &second));
    assert_ne!(
        first.hunks[0].lines[0].spans,
        [] as [crate::syntax::MergedSpan; 0]
    );
}

#[test]
fn different_paths_with_identical_bytes_build_separate_current_sources() {
    let (dir, repo) = repo_with_file("main.rs", "let total = 1;\n");
    fs::write(dir.path().join("notes.nolang"), "let total = 1;\n").unwrap();
    let mut index = repo.index().unwrap();
    index
        .add_path(std::path::Path::new("notes.nolang"))
        .unwrap();
    index.write().unwrap();
    let cache = CurrentSourceCache::default();

    let rust = cache.current_file_diff(&repo, "main.rs").unwrap();
    let text = cache.current_file_diff(&repo, "notes.nolang").unwrap();
    let rust_again = cache.current_file_diff(&repo, "main.rs").unwrap();

    assert_eq!(text.path, "notes.nolang");
    assert_eq!(
        text.hunks[0].lines[0].spans,
        [] as [crate::syntax::MergedSpan; 0]
    );
    assert!(!Arc::ptr_eq(&rust, &text));
    assert!(!Arc::ptr_eq(&rust, &rust_again));
}

#[test]
fn edited_bytes_replace_the_cached_current_source() {
    let (dir, repo) = repo_with_file("main.rs", "let total = 1;\n");
    let cache = CurrentSourceCache::default();
    let first = cache.current_file_diff(&repo, "main.rs").unwrap();
    fs::write(dir.path().join("main.rs"), "let total = 2;\n").unwrap();

    let edited = cache.current_file_diff(&repo, "main.rs").unwrap();
    let edited_again = cache.current_file_diff(&repo, "main.rs").unwrap();

    assert_eq!(contents(&edited), vec!["let total = 2;\n"]);
    assert!(!Arc::ptr_eq(&first, &edited));
    assert!(Arc::ptr_eq(&edited, &edited_again));
}

fn working_tree_version_id(repo: &git2::Repository, path: &str) -> String {
    trunk_git::shown_file::version_of(repo, trunk_git::shown_file::ShownFile::WorkingTree, path)
        .unwrap()
        .unwrap()
        .id()
        .unwrap()
        .to_string()
}

#[test]
fn the_current_file_carries_the_id_the_credit_reads_on_both_sides() {
    let (dir, repo) = repo_with_file("notes.txt", "one\r\ntwo\r\n");
    fs::write(dir.path().join(".gitattributes"), "*.txt text\n").unwrap();
    let cache = CurrentSourceCache::default();

    let file = cache.current_file_diff(&repo, "notes.txt").unwrap();

    let cleaned = git2::Oid::hash_object(git2::ObjectType::Blob, b"one\ntwo\n").unwrap();
    assert_eq!(file.new_id.as_deref(), Some(cleaned.to_string().as_str()));
    assert_eq!(
        file.new_id,
        Some(working_tree_version_id(&repo, "notes.txt"))
    );
    assert_eq!(file.old_id, file.new_id);
}

#[test]
fn changed_attributes_replace_the_cached_current_source() {
    let (dir, repo) = repo_with_file("notes.txt", "one\r\n");
    // A global core.autocrlf would clean the CR before any attribute does.
    repo.config()
        .unwrap()
        .set_bool("core.autocrlf", false)
        .unwrap();
    let cache = CurrentSourceCache::default();
    let raw = cache.current_file_diff(&repo, "notes.txt").unwrap();
    fs::write(dir.path().join(".gitattributes"), "*.txt text\n").unwrap();

    let cleaned = cache.current_file_diff(&repo, "notes.txt").unwrap();

    assert!(!Arc::ptr_eq(&raw, &cleaned));
    assert_ne!(raw.new_id, cleaned.new_id);
    assert_eq!(
        cleaned.new_id,
        Some(working_tree_version_id(&repo, "notes.txt"))
    );
}

#[test]
fn a_current_file_libgit2_cannot_clean_carries_no_id() {
    let (dir, repo) = repo_with_file("notes.txt", "one\n");
    fs::write(dir.path().join(".gitattributes"), "*.txt filter=lfs\n").unwrap();

    let file = CurrentSourceCache::default()
        .current_file_diff(&repo, "notes.txt")
        .unwrap();

    assert_eq!(contents(&file), vec!["one\n"]);
    assert_eq!(file.new_id, None);
    assert_eq!(file.old_id, None);
}

#[test]
fn different_raw_bytes_with_identical_decoded_text_replace_the_cache() {
    let (dir, repo) = repo_with_file("notes.txt", "initial\n");
    let cache = CurrentSourceCache::default();
    fs::write(dir.path().join("notes.txt"), [0xff]).unwrap();
    let first = cache.current_file_diff(&repo, "notes.txt").unwrap();
    fs::write(dir.path().join("notes.txt"), [0xfe]).unwrap();

    let second = cache.current_file_diff(&repo, "notes.txt").unwrap();

    assert_eq!(contents(&first), contents(&second));
    assert!(!Arc::ptr_eq(&first, &second));
}

#[test]
fn a_payload_over_two_mib_is_returned_without_retention() {
    let content = "x".repeat(1_100_000);
    let (dir, repo) = repo_with_file("large.txt", "small\n");
    let cache = CurrentSourceCache::default();
    cache.current_file_diff(&repo, "large.txt").unwrap();
    fs::write(dir.path().join("large.txt"), &content).unwrap();

    let result = cache.current_file_diff(&repo, "large.txt").unwrap();
    let again = cache.current_file_diff(&repo, "large.txt").unwrap();

    assert_eq!(result.hunks[0].lines[0].content.len(), content.len());
    assert!(!Arc::ptr_eq(&result, &again));
}

#[test]
fn many_short_lines_exceed_the_output_collection_budget() {
    // Input and copied text total 120,000 bytes; the DiffLine vector must count.
    let content = "x\n".repeat(30_000);
    let (_dir, repo) = repo_with_file("many.txt", &content);
    let cache = CurrentSourceCache::default();

    let first = cache.current_file_diff(&repo, "many.txt").unwrap();
    let second = cache.current_file_diff(&repo, "many.txt").unwrap();

    assert_eq!(first.hunks[0].lines.len(), 30_000);
    assert!(!Arc::ptr_eq(&first, &second));
}

#[test]
fn a_deleted_cached_file_is_refused() {
    let (dir, repo) = repo_with_file("notes.txt", "one\n");
    let cache = CurrentSourceCache::default();
    cache.current_file_diff(&repo, "notes.txt").unwrap();
    fs::remove_file(dir.path().join("notes.txt")).unwrap();

    let error = cache.current_file_diff(&repo, "notes.txt").unwrap_err();

    assert_eq!(error.code, Code::NotFound);
}

#[test]
fn a_deindexed_cached_file_is_refused() {
    let (_dir, repo) = repo_with_file("notes.txt", "one\n");
    let cache = CurrentSourceCache::default();
    cache.current_file_diff(&repo, "notes.txt").unwrap();
    let mut index = repo.index().unwrap();
    index
        .remove_path(std::path::Path::new("notes.txt"))
        .unwrap();
    index.write().unwrap();

    let error = cache.current_file_diff(&repo, "notes.txt").unwrap_err();

    assert_eq!(error.code, Code::NotFound);
}

#[cfg(unix)]
#[test]
fn a_symlink_replacing_a_cached_file_is_refused() {
    let (dir, repo) = repo_with_file("notes.txt", "one\n");
    let cache = CurrentSourceCache::default();
    cache.current_file_diff(&repo, "notes.txt").unwrap();
    fs::write(dir.path().join("secret.env"), "DUMMY_SECRET\n").unwrap();
    fs::remove_file(dir.path().join("notes.txt")).unwrap();
    std::os::unix::fs::symlink("secret.env", dir.path().join("notes.txt")).unwrap();

    let error = cache.current_file_diff(&repo, "notes.txt").unwrap_err();

    assert_eq!(error.code, Code::NotFound);
    assert!(!error.message.contains("DUMMY_SECRET"));
}

#[test]
fn a_binary_transition_replaces_a_cached_text_view() {
    let (dir, repo) = repo_with_file("notes.txt", "one\n");
    let cache = CurrentSourceCache::default();
    let text_before = cache.current_file_diff(&repo, "notes.txt").unwrap();
    fs::write(dir.path().join("notes.txt"), [0, 1, 2]).unwrap();

    let binary = cache.current_file_diff(&repo, "notes.txt").unwrap();
    fs::write(dir.path().join("notes.txt"), "one\n").unwrap();
    let text_after = cache.current_file_diff(&repo, "notes.txt").unwrap();

    assert!(binary.is_binary);
    assert_eq!(binary.hunks, [] as [crate::file_diff::DiffHunk; 0]);
    assert_eq!(contents(&text_after), vec!["one\n"]);
    assert!(!Arc::ptr_eq(&text_before, &text_after));
}

#[test]
fn text_after_binary_is_read_and_cached_again() {
    let (dir, repo) = repo_with_file("notes.txt", "one\n");
    let cache = CurrentSourceCache::default();
    fs::write(dir.path().join("notes.txt"), [0, 1, 2]).unwrap();
    cache.current_file_diff(&repo, "notes.txt").unwrap();
    fs::write(dir.path().join("notes.txt"), "two\n").unwrap();

    let text = cache.current_file_diff(&repo, "notes.txt").unwrap();
    let text_again = cache.current_file_diff(&repo, "notes.txt").unwrap();

    assert_eq!(contents(&text), vec!["two\n"]);
    assert!(Arc::ptr_eq(&text, &text_again));
}

#[test]
fn renders_every_line_of_an_unchanged_file_as_context() {
    let (_dir, repo) = repo_with_file("notes.txt", "one\ntwo\nthree\n");

    let fd = CurrentSourceCache::default()
        .current_file_diff(&repo, "notes.txt")
        .unwrap();

    assert_eq!(contents(&fd), vec!["one\n", "two\n", "three\n"]);
    assert!(
        fd.hunks[0]
            .lines
            .iter()
            .all(|l| l.origin == DiffOrigin::Context),
        "a file with no pending change has no added or deleted lines"
    );
}

#[test]
fn reads_a_nested_tracked_file_at_its_full_path() {
    let (_dir, repo) = repo_with_file("nested/notes.txt", "one\ntwo\n");

    let fd = CurrentSourceCache::default()
        .current_file_diff(&repo, "nested/notes.txt")
        .unwrap();

    assert_eq!(fd.path, "nested/notes.txt");
    assert_eq!(contents(&fd), vec!["one\n", "two\n"]);
}

#[test]
fn numbers_lines_from_one_on_both_sides() {
    let (_dir, repo) = repo_with_file("notes.txt", "one\ntwo\n");

    let fd = CurrentSourceCache::default()
        .current_file_diff(&repo, "notes.txt")
        .unwrap();

    let numbers: Vec<(Option<u32>, Option<u32>)> = fd.hunks[0]
        .lines
        .iter()
        .map(|l| (l.old_lineno, l.new_lineno))
        .collect();
    assert_eq!(numbers, vec![(Some(1), Some(1)), (Some(2), Some(2))]);
}

#[test]
fn carries_a_hunk_spanning_the_whole_file() {
    let (_dir, repo) = repo_with_file("notes.txt", "one\ntwo\nthree\n");

    let fd = CurrentSourceCache::default()
        .current_file_diff(&repo, "notes.txt")
        .unwrap();

    let hunk = &fd.hunks[0];
    assert_eq!(
        (
            hunk.new_start,
            hunk.new_lines,
            hunk.old_start,
            hunk.old_lines
        ),
        (1, 3, 1, 3)
    );
}

#[test]
fn syntax_highlights_the_content() {
    let (_dir, repo) = repo_with_file("main.rs", "let total = 1;\n");

    let fd = CurrentSourceCache::default()
        .current_file_diff(&repo, "main.rs")
        .unwrap();

    assert!(
        !fd.hunks[0].lines[0].spans.is_empty(),
        "a current-file view renders with the same highlighting as a diff"
    );
}

#[test]
fn keeps_a_final_line_without_a_trailing_newline() {
    let (_dir, repo) = repo_with_file("notes.txt", "one\ntwo");

    let fd = CurrentSourceCache::default()
        .current_file_diff(&repo, "notes.txt")
        .unwrap();

    assert_eq!(contents(&fd), vec!["one\n", "two"]);
}

#[test]
fn an_empty_file_has_no_hunks() {
    let (_dir, repo) = repo_with_file("empty.txt", "");

    let fd = CurrentSourceCache::default()
        .current_file_diff(&repo, "empty.txt")
        .unwrap();

    assert_eq!(fd.hunks, [] as [crate::file_diff::DiffHunk; 0]);
}

#[test]
fn a_binary_file_is_flagged_and_carries_no_lines() {
    let dir = TempDir::new().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();
    fs::write(dir.path().join("blob.bin"), [0x00, 0x01, 0x02]).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new("blob.bin")).unwrap();
    index.write().unwrap();
    drop(index);

    let fd = CurrentSourceCache::default()
        .current_file_diff(&repo, "blob.bin")
        .unwrap();

    assert!(fd.is_binary);
    assert_eq!(fd.hunks, [] as [crate::file_diff::DiffHunk; 0]);
}

#[test]
fn a_binary_file_names_its_size_on_disk() {
    let dir = TempDir::new().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();
    fs::write(dir.path().join("blob.bin"), [0x00, 0x01, 0x02]).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new("blob.bin")).unwrap();
    index.write().unwrap();
    drop(index);

    let fd = CurrentSourceCache::default()
        .current_file_diff(&repo, "blob.bin")
        .unwrap();

    assert_eq!((fd.old_size, fd.new_size), (None, Some(3)));
}

fn assert_refused(file_path: &str) {
    let dir = TempDir::new().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();

    let err = CurrentSourceCache::default()
        .current_file_diff(&repo, file_path)
        .unwrap_err();

    assert_eq!(err.code, Code::NotFound, "{file_path} should be refused");
}

macro_rules! refuses_path {
    ($($name:ident => $file_path:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert_refused($file_path);
            }
        )*
    };
}

refuses_path! {
    an_absolute_path_is_refused => "/etc/passwd";
    a_doubled_root_path_is_refused => "//etc/passwd";
    the_root_itself_is_refused => "/";
    a_dot_prefixed_path_is_refused => "./a.txt";
    the_empty_path_is_refused => "";
    a_path_holding_a_nul_byte_is_refused => "a\0b";
    the_current_directory_is_refused => ".";
}

#[test]
fn a_path_escaping_the_repository_is_refused() {
    let outside = TempDir::new().unwrap();
    fs::write(outside.path().join("secret.txt"), "leaked\n").unwrap();
    let inside = TempDir::new().unwrap();
    let repo = git2::Repository::init(inside.path().join("repo")).unwrap();
    let escape = format!(
        "../../{}/secret.txt",
        outside.path().file_name().unwrap().to_str().unwrap()
    );

    let err = CurrentSourceCache::default()
        .current_file_diff(&repo, &escape)
        .unwrap_err();

    assert_eq!(
        err.code,
        Code::NotFound,
        "a path resolving outside the repository is refused"
    );
}

#[test]
fn a_tracked_symlink_into_the_repository_cannot_read_an_ignored_file() {
    let dir = TempDir::new().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();
    fs::write(dir.path().join(".gitignore"), "secret.env\n").unwrap();
    fs::write(dir.path().join("secret.env"), "TOKEN=abc123\n").unwrap();
    std::os::unix::fs::symlink("secret.env", dir.path().join("leak.txt")).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new("leak.txt")).unwrap();
    index.write().unwrap();
    drop(index);

    let err = CurrentSourceCache::default()
        .current_file_diff(&repo, "leak.txt")
        .unwrap_err();

    assert_eq!(
        err.code,
        Code::NotFound,
        "a symlink git tracks must not hand back the ignored file it points at"
    );
}

#[test]
fn a_regular_index_entry_replaced_by_a_worktree_symlink_is_refused() {
    let (dir, repo) = repo_with_file("leak.txt", "tracked\n");
    fs::write(dir.path().join("secret.env"), "DUMMY_SECRET\n").unwrap();
    fs::remove_file(dir.path().join("leak.txt")).unwrap();
    std::os::unix::fs::symlink("secret.env", dir.path().join("leak.txt")).unwrap();

    let err = CurrentSourceCache::default()
        .current_file_diff(&repo, "leak.txt")
        .unwrap_err();

    assert_eq!(err.code, Code::NotFound);
    assert!(!err.message.contains("DUMMY_SECRET"));
}

#[test]
fn a_regular_index_entry_below_a_symlinked_parent_is_refused() {
    let (dir, repo) = repo_with_file("alias/private", "tracked\n");
    fs::remove_file(dir.path().join("alias/private")).unwrap();
    fs::remove_dir(dir.path().join("alias")).unwrap();
    fs::write(dir.path().join(".git/private"), "DUMMY_SECRET\n").unwrap();
    std::os::unix::fs::symlink(".git", dir.path().join("alias")).unwrap();

    let err = CurrentSourceCache::default()
        .current_file_diff(&repo, "alias/private")
        .unwrap_err();

    assert_eq!(err.code, Code::NotFound);
    assert!(!err.message.contains("DUMMY_SECRET"));
}

#[test]
fn an_untracked_file_inside_the_repository_is_refused() {
    let (dir, repo) = repo_with_file("tracked.txt", "one\n");
    fs::write(dir.path().join("untracked.txt"), "two\n").unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new("tracked.txt")).unwrap();
    index.write().unwrap();
    drop(index);

    let err = CurrentSourceCache::default()
        .current_file_diff(&repo, "untracked.txt")
        .unwrap_err();

    assert_eq!(err.code, Code::NotFound);
}

#[test]
fn a_missing_file_is_not_found() {
    let (_dir, repo) = repo_with_file("present.txt", "one\n");

    let err = CurrentSourceCache::default()
        .current_file_diff(&repo, "absent.txt")
        .unwrap_err();

    assert_eq!(err.code, Code::NotFound);
}

#[test]
fn a_tracked_file_missing_from_the_worktree_is_not_found() {
    let (dir, repo) = repo_with_file("present.txt", "one\n");
    fs::remove_file(dir.path().join("present.txt")).unwrap();

    let err = CurrentSourceCache::default()
        .current_file_diff(&repo, "present.txt")
        .unwrap_err();

    assert_eq!(err.code, Code::NotFound);
}

#[test]
fn a_tracked_file_replaced_by_a_directory_is_not_found() {
    let (dir, repo) = repo_with_file("present.txt", "one\n");
    fs::remove_file(dir.path().join("present.txt")).unwrap();
    fs::create_dir(dir.path().join("present.txt")).unwrap();

    let err = CurrentSourceCache::default()
        .current_file_diff(&repo, "present.txt")
        .unwrap_err();

    assert_eq!(err.code, Code::NotFound);
}

#[test]
fn an_unreadable_index_is_reported_as_not_found() {
    let (dir, repo) = repo_with_file("present.txt", "one\n");
    drop(repo);
    fs::write(dir.path().join(".git/index"), "not a git index").unwrap();
    let repo = git2::Repository::open(dir.path()).unwrap();

    let err = CurrentSourceCache::default()
        .current_file_diff(&repo, "present.txt")
        .unwrap_err();

    assert_eq!(err.code, Code::NotFound);
}
