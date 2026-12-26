use super::WorkingTreeEdit;
use crate::blob_reader::test_repo;
use crate::error::Code;

#[test]
fn a_file_the_disk_has_no_room_for_keeps_what_it_held() {
    let (root, repo, _) = test_repo::with_three_revs();
    let edit = WorkingTreeEdit::open(&repo, "doc.md").unwrap();

    let refusal = with_room_for(8, || edit.overwrite(b"a longer text")).unwrap_err();

    assert_eq!(refusal.code, Code::WriteError);
    assert_eq!(
        std::fs::read(root.path().join("doc.md")).unwrap(),
        b"workdir"
    );
}

#[test]
fn a_file_that_cannot_be_put_back_is_reported_as_damaged() {
    let (_root, repo, _) = test_repo::with_three_revs();
    let edit = WorkingTreeEdit::open(&repo, "doc.md").unwrap();

    let refusal = with_room_for(3, || edit.overwrite(b"a longer text")).unwrap_err();

    assert_eq!(refusal.code, Code::WriteError);
    assert!(refusal.message.contains("may now be incomplete"));
}

#[test]
fn a_file_another_program_saved_since_it_was_read_is_left_as_that_program_wrote_it() {
    let (root, repo, _) = test_repo::with_three_revs();
    let edit = WorkingTreeEdit::open(&repo, "doc.md").unwrap();
    std::fs::write(root.path().join("doc.md"), "their edit").unwrap();

    let refusal = edit.overwrite(b"resolved").unwrap_err();

    assert_eq!(refusal.code, Code::ConflictChanged);
    assert_eq!(
        std::fs::read(root.path().join("doc.md")).unwrap(),
        b"their edit"
    );
}

#[test]
fn a_link_put_in_the_files_place_is_not_written_through() {
    let (root, repo, _) = test_repo::with_three_revs();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("target.md");
    std::fs::write(&target, "workdir").unwrap();
    let edit = WorkingTreeEdit::open(&repo, "doc.md").unwrap();
    std::fs::remove_file(root.path().join("doc.md")).unwrap();
    std::os::unix::fs::symlink(&target, root.path().join("doc.md")).unwrap();

    let refusal = edit.overwrite(b"resolved").unwrap_err();

    assert_eq!(refusal.code, Code::ConflictChanged);
    assert_eq!(std::fs::read(target).unwrap(), b"workdir");
}

/// Runs `act` in a process that can grow no file past `bytes`.
fn with_room_for<T>(bytes: libc::rlim_t, act: impl FnOnce() -> T) -> T {
    let mut before = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: the call only fills in `before`.
    assert_eq!(
        unsafe { libc::getrlimit(libc::RLIMIT_FSIZE, &raw mut before) },
        0
    );
    // A process past its limit is killed unless it ignores the signal that says so.
    // SAFETY: ignoring a signal runs no code.
    unsafe { libc::signal(libc::SIGXFSZ, libc::SIG_IGN) };

    set_file_limit(&libc::rlimit {
        rlim_cur: bytes,
        ..before
    });
    let done = act();
    set_file_limit(&before);

    done
}

fn set_file_limit(limit: &libc::rlimit) {
    // SAFETY: the call only reads `limit`.
    assert_eq!(unsafe { libc::setrlimit(libc::RLIMIT_FSIZE, limit) }, 0);
}
