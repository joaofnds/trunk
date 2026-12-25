use super::without_links::no_link_open_options;
use super::*;
use cap_std::fs::Dir;
use std::fs;
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;
use tempfile::TempDir;

fn repo_with_tracked_file(path: &str, content: &str) -> (TempDir, git2::Repository) {
    let dir = TempDir::new().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();
    let file = dir.path().join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, content).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(path)).unwrap();
    index.write().unwrap();
    drop(index);
    (dir, repo)
}

#[test]
fn a_later_edit_above_a_hunk_cannot_supply_its_syntax_context() {
    let (dir, repo) = repo_with_tracked_file("main.rs", "// old\nlet x = 1;\n");
    let expected = repo
        .index()
        .unwrap()
        .get_path(Path::new("main.rs"), 0)
        .unwrap()
        .id;
    fs::write(dir.path().join("main.rs"), "/* new\nlet x = 1;\n").unwrap();

    assert_eq!(working_tree_diff_source(&repo, "main.rs", expected), None);
}

#[test]
fn no_link_read_returns_nested_regular_file_bytes() {
    let (_dir, repo) = repo_with_tracked_file("nested/file.txt", "ordinary");

    let file = read_working_tree_file_without_links(&repo, "nested/file.txt").unwrap();

    assert_eq!(file, WorkingTreeFile::Text(b"ordinary".to_vec()));
}

#[test]
fn raw_read_returns_the_bytes_of_a_file_with_a_nul() {
    let (_dir, repo) = repo_with_tracked_file("data.bin", "a\0b");

    let read = read_working_tree_bytes_without_links(&repo, "data.bin", 3).unwrap();

    assert_eq!(read, BoundedRead::Bytes(b"a\0b".to_vec()));
}

#[test]
fn raw_read_stops_at_a_file_over_the_limit() {
    let (_dir, repo) = repo_with_tracked_file("big.txt", "abcd");

    let read = read_working_tree_bytes_without_links(&repo, "big.txt", 3).unwrap();

    assert_eq!(read, BoundedRead::OverLimit);
}

#[test]
fn raw_read_reports_a_final_symlink_without_following_it() {
    let (dir, repo) = repo_with_tracked_file("target.txt", "DUMMY_SECRET");
    std::os::unix::fs::symlink("target.txt", dir.path().join("link.txt")).unwrap();

    let read = read_working_tree_bytes_without_links(&repo, "link.txt", 64).unwrap();

    assert_eq!(read, BoundedRead::Link);
}

#[test]
fn no_link_read_preserves_the_bare_repo_error() {
    let dir = TempDir::new().unwrap();
    let repo = git2::Repository::init_bare(dir.path()).unwrap();

    let error = read_working_tree_file_without_links(&repo, "file.txt").unwrap_err();

    assert_eq!(error.code, Code::BareRepo);
}

#[test]
fn no_link_read_refuses_a_final_symlink() {
    let (dir, repo) = repo_with_tracked_file("target.txt", "DUMMY_SECRET");
    std::os::unix::fs::symlink("target.txt", dir.path().join("link.txt")).unwrap();

    let error = read_working_tree_file_without_links(&repo, "link.txt").unwrap_err();

    assert_eq!(error.code, Code::NotFound);
    assert!(!error.message.contains("DUMMY_SECRET"));
}

#[test]
fn no_link_read_refuses_a_symlinked_parent() {
    let (dir, repo) = repo_with_tracked_file("protected/secret.txt", "DUMMY_SECRET");
    std::os::unix::fs::symlink("protected", dir.path().join("alias")).unwrap();

    let error = read_working_tree_file_without_links(&repo, "alias/secret.txt").unwrap_err();

    assert_eq!(error.code, Code::NotFound);
    assert!(!error.message.contains("DUMMY_SECRET"));
}

#[test]
fn no_link_read_reports_a_directory_as_not_found() {
    let (dir, repo) = repo_with_tracked_file("tracked.txt", "ordinary");
    fs::create_dir(dir.path().join("directory")).unwrap();

    let error = read_working_tree_file_without_links(&repo, "directory").unwrap_err();

    assert_eq!(error.code, Code::NotFound);
}

#[test]
fn no_link_read_reports_permission_denied_as_io_error() {
    let (dir, repo) = repo_with_tracked_file("private.txt", "ordinary");
    let path = dir.path().join("private.txt");
    let original = fs::metadata(&path).unwrap().permissions();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o0)).unwrap();

    let result = read_working_tree_file_without_links(&repo, "private.txt");

    fs::set_permissions(&path, original).unwrap();
    assert_eq!(result.unwrap_err().code, Code::IoError);
}

#[test]
fn no_link_read_reports_a_fifo_as_not_found() {
    let (dir, repo) = repo_with_tracked_file("pipe", "ordinary");
    fs::remove_file(dir.path().join("pipe")).unwrap();
    let status = Command::new("mkfifo")
        .arg(dir.path().join("pipe"))
        .status()
        .unwrap();
    assert!(status.success());
    let _writer = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(dir.path().join("pipe"))
        .unwrap();

    let result = read_tracked_working_tree_file(&repo, "pipe");

    assert_eq!(result.unwrap_err().code, Code::NotFound);
}

#[test]
fn a_tracked_read_reports_an_index_it_cannot_read() {
    let (dir, _repo) = repo_with_tracked_file("tracked.txt", "ordinary");
    fs::write(dir.path().join(".git/index"), "not an index").unwrap();
    let reopened = git2::Repository::open(dir.path()).unwrap();

    let error = read_tracked_working_tree_file(&reopened, "tracked.txt").unwrap_err();

    assert_eq!(error.code, Code::GitError, "{error:?}");
}

#[test]
fn no_link_final_open_is_nonblocking() {
    let (dir, _repo) = repo_with_tracked_file("pipe", "ordinary");
    fs::remove_file(dir.path().join("pipe")).unwrap();
    let status = Command::new("mkfifo")
        .arg(dir.path().join("pipe"))
        .status()
        .unwrap();
    assert!(status.success());
    let _writer = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(dir.path().join("pipe"))
        .unwrap();
    let directory = Dir::open_ambient_dir(dir.path(), cap_std::ambient_authority()).unwrap();
    let file = directory
        .open_with("pipe", &no_link_open_options())
        .unwrap();

    // SAFETY: F_GETFL only queries the valid descriptor borrowed from `file`.
    let flags = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETFL) };

    assert_ne!(flags, -1);
    assert_ne!(flags & libc::O_NONBLOCK, 0);
}

macro_rules! rejects_invalid_path {
        ($($name:ident => $path:expr;)*) => {
            $(
                #[test]
                fn $name() {
                    let (_dir, repo) = repo_with_tracked_file("tracked.txt", "ordinary");

                    let error =
                        read_working_tree_file_without_links(&repo, $path).unwrap_err();

                    assert_eq!(error.code, Code::NotFound);
                }
            )*
        };
    }

rejects_invalid_path! {
    no_link_read_rejects_an_empty_path => "";
    no_link_read_rejects_the_current_directory => ".";
    no_link_read_rejects_a_parent_component => "../tracked.txt";
    no_link_read_rejects_an_absolute_path => "/tracked.txt";
    no_link_read_rejects_a_nul_byte => "a\0b";
}
