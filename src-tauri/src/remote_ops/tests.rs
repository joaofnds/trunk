use super::*;
use crate::repo_path::fixture::REPO;

fn repo() -> RemoteTarget<'static> {
    worktree(&REPO, "/shared.git")
}

fn worktree<'a>(path: &'a RepoPath, common: &'a str) -> RemoteTarget<'a> {
    RemoteTarget {
        path,
        common: Path::new(common),
    }
}

async fn waits_behind_background<F: std::future::Future + Unpin>(
    running: &Mutex<RemoteOps>,
    user: &mut F,
) -> bool {
    tokio::select! {
        biased;
        _ = user => false,
        () = RemoteOps::until_waiting(running, repo().path) => true,
    }
}

#[tokio::test]
async fn a_user_operation_waits_for_a_background_fetch_and_then_runs() {
    let running = Mutex::new(RemoteOps::default());
    let background = running.lock().unwrap().reserve_background(repo()).unwrap();
    let mut user = std::pin::pin!(RemoteReservation::acquire_foreground_when_free(
        &running,
        repo(),
        || true,
    ));
    assert!(waits_behind_background(&running, &mut user).await);

    running.lock().unwrap().complete(background);
    let reservation = user.await;

    assert!(reservation.is_ok());
    assert!(running.lock().unwrap().busy(repo().path));
}

#[test]
fn cancelling_does_not_admit_a_new_operation_before_the_old_one_exits() {
    let mut running = RemoteOps::default();
    running.reserve_background(repo()).unwrap();

    running.cancel(repo().path);
    let next = running.reserve_foreground(repo());

    assert_eq!(next.unwrap_err().code, Code::OpInProgress);
}

#[tokio::test]
async fn no_background_fetch_starts_while_a_user_operation_waits() {
    let running = Mutex::new(RemoteOps::default());
    let background = running.lock().unwrap().reserve_background(repo()).unwrap();
    let mut user = std::pin::pin!(RemoteReservation::acquire_foreground_when_free(
        &running,
        repo(),
        || true,
    ));
    assert!(waits_behind_background(&running, &mut user).await);
    running.lock().unwrap().complete(background);

    let next = running.lock().unwrap().reserve_background(repo());

    assert_eq!(next.unwrap_err().code, Code::OpInProgress);
    assert!(user.await.is_ok());
}

#[tokio::test]
async fn a_user_operation_is_refused_while_another_user_operation_runs() {
    let running = Mutex::new(RemoteOps::default());
    let first = RemoteReservation::acquire_foreground_when_free(&running, repo(), || true)
        .await
        .unwrap();

    let second = RemoteReservation::acquire_foreground_when_free(&running, repo(), || true).await;

    assert_eq!(second.err().unwrap().code, Code::OpInProgress);
    drop(first);
}

#[tokio::test]
async fn cancelling_a_waiting_user_operation_leaves_the_background_fetch_running() {
    let running = Mutex::new(RemoteOps::default());
    let background = running.lock().unwrap().reserve_background(repo()).unwrap();
    let mut user = std::pin::pin!(RemoteReservation::acquire_foreground_when_free(
        &running,
        repo(),
        || true,
    ));
    assert!(waits_behind_background(&running, &mut user).await);

    let stopped = running.lock().unwrap().cancel(repo().path);
    let reservation = user.await;

    assert!(stopped.is_none());
    assert_eq!(reservation.err().unwrap().code, Code::Cancelled);
    assert!(!running.lock().unwrap().operations[&background].cancelled);
}

#[tokio::test]
async fn a_user_operation_given_up_while_waiting_leaves_its_place() {
    let running = Mutex::new(RemoteOps::default());
    let background = running.lock().unwrap().reserve_background(repo()).unwrap();
    let mut user = Box::pin(RemoteReservation::acquire_foreground_when_free(
        &running,
        repo(),
        || true,
    ));
    assert!(waits_behind_background(&running, &mut user).await);

    drop(user);
    running.lock().unwrap().complete(background);

    assert!(running.lock().unwrap().reserve_background(repo()).is_ok());
}

#[tokio::test]
async fn ref_reconciliation_excludes_a_new_background_owner() {
    let running = Mutex::new(RemoteOps::default());
    let observation = wait_background_idle(&running, repo().common).await;

    let attempted = running.lock().unwrap().reserve_background(repo());

    assert_eq!(attempted.unwrap_err().code, Code::OpInProgress);
    drop(observation);
    assert!(running.lock().unwrap().reserve_background(repo()).is_ok());
}

#[tokio::test]
async fn ref_reconciliation_allows_foreground_and_unrelated_background_work() {
    let running = Mutex::new(RemoteOps::default());
    let first = wait_background_idle(&running, repo().common).await;
    let second = wait_background_idle(&running, repo().common).await;
    let foreground = running.lock().unwrap().reserve_foreground(repo()).unwrap();
    running.lock().unwrap().complete(foreground);
    let unrelated = running
        .lock()
        .unwrap()
        .reserve_background(worktree(&"/other".into(), "/other.git"))
        .unwrap();
    running.lock().unwrap().complete(unrelated);
    drop(first);

    assert!(running.lock().unwrap().reserve_background(repo()).is_err());
    drop(second);
    assert!(running.lock().unwrap().reserve_background(repo()).is_ok());
}

#[cfg(unix)]
#[test]
fn foreground_cancellation_lets_git_remove_transaction_locks() {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    let temp = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init_bare(temp.path()).unwrap();
    let tree_oid = repo.treebuilder(None).unwrap().write().unwrap();
    let tree = repo.find_tree(tree_oid).unwrap();
    let signature = git2::Signature::now("Test", "test@example.com").unwrap();
    let oid = repo
        .commit(None, &signature, &signature, "Initial", &tree, &[])
        .unwrap();
    let mut child = Command::new("git")
        .args(["update-ref", "--stdin"])
        .current_dir(temp.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    writeln!(input, "start\ncreate refs/heads/topic {oid}\nprepare").unwrap();
    input.flush().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    output.read_line(&mut line).unwrap();
    assert_eq!(line.trim(), "start: ok");
    line.clear();
    output.read_line(&mut line).unwrap();
    assert_eq!(line.trim(), "prepare: ok");
    assert!(repo.path().join("refs/heads/topic.lock").exists());

    RemoteProcess { pid: child.id() }.stop();
    let status = child.wait().unwrap();

    assert!(!status.success());
    assert!(!repo.path().join("refs/heads/topic.lock").exists());
    assert!(repo.find_reference("refs/heads/topic").is_err());
}

#[cfg(unix)]
#[test]
fn a_quit_stops_a_background_fetch() {
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    let running = Mutex::new(RemoteOps::default());
    let reservation =
        RemoteReservation::acquire_background_checked(&running, repo(), || true).unwrap();
    let mut fetching = std::process::Command::new("cat")
        .stdin(std::process::Stdio::piped())
        .process_group(0)
        .spawn()
        .unwrap();
    reservation.attach(RemoteProcess { pid: fetching.id() });

    running.lock().unwrap().stop_background();

    let ended = fetching.wait().unwrap();
    reservation.exited();
    assert_eq!(ended.signal(), Some(libc::SIGTERM));
    assert!(reservation.cancelled());
}

#[test]
fn a_quit_lets_no_other_background_fetch_start() {
    let mut operations = RemoteOps::default();

    operations.stop_background();

    let refused = operations.reserve_background(repo()).unwrap_err();
    assert_eq!(refused.code, Code::Cancelled);
}

#[test]
fn a_quit_leaves_a_user_operation_running() {
    let mut operations = RemoteOps::default();
    let user = operations.reserve_foreground(repo()).unwrap();

    operations.stop_background();

    assert!(!operations.is_cancelled(user));
}

#[test]
fn worktree_aliases_share_exclusion_and_old_completion_cannot_release_a_new_owner() {
    let mut operations = RemoteOps::default();
    let first = operations
        .reserve_background(worktree(&"worktree-a".into(), "canonical-common"))
        .unwrap();
    assert!(
        operations
            .reserve_foreground(worktree(&"worktree-b".into(), "canonical-common"))
            .is_err()
    );
    assert!(
        operations
            .reserve_background(worktree(&"another-repo".into(), "another-common"))
            .is_err()
    );
    operations.complete(first);
    let second = operations
        .reserve_foreground(worktree(&"worktree-b".into(), "canonical-common"))
        .unwrap();
    operations.complete(first);
    assert!(operations.busy(&"worktree-b".into()));
    operations.complete(second);
    assert!(!operations.busy(&"worktree-b".into()));
}
