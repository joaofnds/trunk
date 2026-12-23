use super::*;

/// A login shell made of `body`, in a directory the test owns.
#[cfg(unix)]
fn shell(body: &str) -> (tempfile::TempDir, String) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("shell.sh");
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    let path = path.to_str().unwrap().to_owned();

    (directory, path)
}

#[cfg(unix)]
#[test]
fn a_login_shell_gives_the_path_it_prints() {
    let (_directory, shell) = shell(&format!(
        "printf '{PATH_BEGIN}/opt/user/bin:/usr/bin{PATH_END}'"
    ));

    let path = from_login_shell(&shell, Stopper::Deadline);

    assert_eq!(path.as_deref(), Some("/opt/user/bin:/usr/bin"));
}

#[cfg(unix)]
#[test]
fn a_login_shell_gives_its_path_while_a_job_it_started_still_runs() {
    let (_directory, shell) = shell(&format!(
        "sleep 86400 &\necho $! > \"$0.job\"\nprintf '{PATH_BEGIN}/opt/user/bin{PATH_END}'"
    ));

    let path = from_login_shell(&shell, Stopper::Deadline);

    let job = std::fs::read_to_string(format!("{shell}.job")).unwrap();
    unsafe { libc::kill(job.trim().parse().unwrap(), libc::SIGKILL) };
    assert_eq!(path.as_deref(), Some("/opt/user/bin"));
}

#[cfg(unix)]
#[test]
fn a_login_shell_out_of_time_gives_no_path() {
    let (_directory, shell) = shell("exec sleep 86400");

    assert_eq!(ask_login_shell(&shell, Stopper::Deadline, |_| None), None);
}

/// A login shell that never answers and started a job, both holding `alive` open for
/// as long as they run.
#[cfg(unix)]
struct HungShell {
    _directory: tempfile::TempDir,
    path: String,
    opening: std::thread::JoinHandle<std::fs::File>,
}

#[cfg(unix)]
impl HungShell {
    fn install() -> Self {
        let (directory, path) = shell("exec 3>\"$0.alive\"\nsleep 86400 &\necho started >&3\nwait");
        let alive = format!("{path}.alive");
        let fifo = std::ffi::CString::new(alive.as_str()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);

        Self {
            _directory: directory,
            path,
            opening: std::thread::spawn(move || std::fs::File::open(alive).unwrap()),
        }
    }

    fn wait_until_started(self) -> StartedShell {
        let mut alive = std::io::BufReader::new(self.opening.join().unwrap());
        std::io::BufRead::read_line(&mut alive, &mut String::new()).unwrap();

        StartedShell { alive }
    }
}

#[cfg(unix)]
struct StartedShell {
    alive: std::io::BufReader<std::fs::File>,
}

#[cfg(unix)]
impl StartedShell {
    fn wait_until_gone_with_its_job(mut self) {
        std::io::Read::read_to_end(&mut self.alive, &mut Vec::new()).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn a_login_shell_out_of_time_is_stopped_with_everything_it_started() {
    let shell = HungShell::install();
    let path = shell.path.clone();
    let mut started = None;

    ask_login_shell(&path, Stopper::Deadline, |_| {
        started = Some(shell.wait_until_started());
        None
    });

    started.unwrap().wait_until_gone_with_its_job();
}

#[cfg(unix)]
#[test]
fn a_login_shell_still_being_asked_is_stopped_with_everything_it_started() {
    let shell = HungShell::install();
    let path = shell.path.clone();
    let asking = std::thread::spawn(move || {
        ask_login_shell(&path, Stopper::Deadline, |answer| answer.recv().ok())
    });
    let started = shell.wait_until_started();

    stop_background();

    started.wait_until_gone_with_its_job();
    assert_eq!(asking.join().unwrap(), None);
}

#[cfg(unix)]
#[test]
fn ending_the_lookup_stops_a_login_shell_that_never_answers() {
    let shell = HungShell::install();
    let path = shell.path.clone();
    *resolving_in_background() = Some(std::thread::spawn(move || {
        ask_login_shell(&path, Stopper::Deadline, |answer| answer.recv().ok());
        ""
    }));
    let started = shell.wait_until_started();

    end_background();

    started.wait_until_gone_with_its_job();
}

#[test]
fn extracts_path_between_markers() {
    let input = format!("{PATH_BEGIN}/opt/homebrew/bin:/usr/bin{PATH_END}");
    assert_eq!(
        parse_marked_path(&input).as_deref(),
        Some("/opt/homebrew/bin:/usr/bin")
    );
}

#[test]
fn ignores_rc_banner_around_markers() {
    let input =
        format!("Welcome to your shell!\n{PATH_BEGIN}/run/current-system/sw/bin{PATH_END}\n");
    assert_eq!(
        parse_marked_path(&input).as_deref(),
        Some("/run/current-system/sw/bin")
    );
}

#[test]
fn returns_none_when_end_marker_missing() {
    let input = format!("{PATH_BEGIN}/usr/bin");
    assert!(parse_marked_path(&input).is_none());
}

#[test]
fn returns_none_when_begin_marker_missing() {
    let input = format!("/usr/bin{PATH_END}");
    assert!(parse_marked_path(&input).is_none());
}

#[test]
fn returns_none_on_empty_path() {
    let input = format!("{PATH_BEGIN}{PATH_END}");
    assert!(parse_marked_path(&input).is_none());
}

#[test]
fn parses_sh_format() {
    let input = r#"PATH="/usr/bin:/opt/homebrew/bin:/usr/sbin"; export PATH;"#;
    assert_eq!(
        parse_path_helper_output(input).as_deref(),
        Some("/usr/bin:/opt/homebrew/bin:/usr/sbin")
    );
}

#[test]
fn parses_csh_format() {
    // path_helper -c outputs: setenv PATH "/usr/bin:/bin";
    let input = r#"setenv PATH "/usr/bin:/bin";"#;
    assert_eq!(
        parse_path_helper_output(input).as_deref(),
        Some("/usr/bin:/bin")
    );
}

#[test]
fn returns_none_on_empty() {
    assert!(parse_path_helper_output("").is_none());
}

#[test]
fn returns_none_on_no_quotes() {
    assert!(parse_path_helper_output("PATH=/usr/bin").is_none());
}

#[test]
fn returns_none_on_single_quote() {
    assert!(parse_path_helper_output(r#"PATH="/usr/bin"#).is_none());
}
