use super::*;

#[cfg(unix)]
#[test]
fn a_git_without_the_flag_that_stops_fetching_is_named() {
    let boundary = Boundary {
        dir: PathBuf::from("/nonexistent"),
        partial_clone: true,
        start: HistoryStart::new(git2::Oid::ZERO_SHA1, "retry.ts"),
    };
    let output = std::process::Output {
        status: std::os::unix::process::ExitStatusExt::from_raw(129 << 8),
        stdout: Vec::new(),
        stderr: b"unknown option: --no-lazy-fetch\n".to_vec(),
    };

    assert_eq!(
        boundary.refusal_of(&output, Code::BlameError).code,
        Code::NeedsNewerGit
    );
}

#[cfg(unix)]
#[test]
fn any_other_refusal_keeps_the_callers_code() {
    let boundary = Boundary {
        dir: PathBuf::from("/nonexistent"),
        partial_clone: true,
        start: HistoryStart::new(git2::Oid::ZERO_SHA1, "retry.ts"),
    };
    let output = std::process::Output {
        status: std::os::unix::process::ExitStatusExt::from_raw(128 << 8),
        stdout: Vec::new(),
        stderr: b"fatal: bad revision\n".to_vec(),
    };

    let error = boundary.refusal_of(&output, Code::FileHistoryError);

    assert_eq!(error.code, Code::FileHistoryError);
    assert!(error.message.contains("bad revision"), "{}", error.message);
}
