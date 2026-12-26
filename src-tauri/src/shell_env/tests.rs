#[cfg(unix)]
mod shells;

use super::*;
#[cfg(unix)]
use shells::{HungShell, shell};

#[cfg(unix)]
#[test]
fn a_login_shell_gives_the_path_it_prints() {
    let (_directory, shell) = shell(&format!(
        "printf '{PATH_BEGIN}/opt/user/bin:/usr/bin{PATH_END}'"
    ));

    let path = from_login_shell(&shell);

    assert_eq!(path.as_deref(), Some("/opt/user/bin:/usr/bin"));
}

#[cfg(unix)]
#[test]
fn a_login_shell_gives_its_path_while_a_job_it_started_still_runs() {
    let (_directory, shell) = shell(&format!(
        "sleep 86400 &\necho $! > \"$0.job\"\nprintf '{PATH_BEGIN}/opt/user/bin{PATH_END}'"
    ));

    let path = from_login_shell(&shell);

    let job = std::fs::read_to_string(format!("{shell}.job")).unwrap();
    unsafe { libc::kill(job.trim().parse().unwrap(), libc::SIGKILL) };
    assert_eq!(path.as_deref(), Some("/opt/user/bin"));
}

#[cfg(unix)]
#[test]
fn a_login_shell_out_of_time_gives_no_path() {
    let (_directory, shell) = shell("exec sleep 86400");

    assert_eq!(ask_login_shell(&shell, |_| None), None);
}

#[cfg(unix)]
#[test]
fn a_login_shell_out_of_time_is_stopped_with_everything_it_started() {
    let shell = HungShell::install();
    let path = shell.path.clone();
    let mut started = None;

    ask_login_shell(&path, |_| {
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
    let asking = std::thread::spawn(move || ask_login_shell(&path, |answer| answer.recv().ok()));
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
        ask_login_shell(&path, |answer| answer.recv().ok());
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
