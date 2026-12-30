mod outputs;

use std::path::Path;
use std::sync::Mutex;

use trunk_git::error::Code;

use super::{ReservedGit, what_git_said};
use crate::remote_ops::{RemoteOps, RemoteReservation, RemoteTarget};
use crate::repo_path::fixture::REPO;
use crate::user_git::tests::late_child::starting_a_late_child;
use outputs::failed;

#[test]
fn what_git_said_puts_stderr_before_stdout() {
    let output = failed("CONFLICT in f\n", "From origin\n");

    assert_eq!(what_git_said(&output), "From origin\nCONFLICT in f");
}

#[test]
fn what_git_said_without_a_word_names_the_exit_code() {
    assert_eq!(
        what_git_said(&failed("", "\n")),
        "git exited with code 1 and printed no reason. A hook may have refused it."
    );
}

#[tokio::test]
async fn a_child_git_starts_as_it_is_cancelled_ends_with_it() {
    let running = Mutex::new(RemoteOps::default());
    let target = RemoteTarget {
        path: &REPO,
        common: Path::new("common"),
    };
    let reservation =
        RemoteReservation::acquire_background_checked(&running, target, || true).unwrap();
    let (git, mut held_open) = starting_a_late_child();
    let git = ReservedGit::start(git, &reservation).unwrap();
    held_open.wait_until_running();
    let process = running.lock().unwrap().cancel(&REPO).unwrap();
    process.stop();

    let error = git.finish().await.unwrap_err();

    assert_eq!(error.code, Code::Cancelled);
    held_open.wait_until_all_ended();
}
