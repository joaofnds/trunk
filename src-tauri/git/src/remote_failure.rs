use crate::error::{Code, TrunkError};

#[must_use]
pub fn classify(stderr: &str) -> TrunkError {
    let lower = stderr.to_lowercase();

    if git_own_lines(&lower).any(|line| {
        line.contains("authentication failed")
            || line.contains("permission denied")
            || line.contains("host key verification failed")
            || line.contains("could not read username")
            || line.contains("could not read password")
    }) {
        TrunkError::new(Code::AuthFailure, stderr)
    } else if lower.contains("remote rejected") || lower.contains("hook declined") {
        // Its own kind, so the user is not offered a force push, which a decline
        // refuses again.
        TrunkError::new(Code::PushDeclined, stderr)
    } else if git_own_lines(&lower).any(|line| {
        line.contains("remote ref updated since checkout") || line.contains("stale info")
    }) {
        TrunkError::new(Code::PushLeaseRefused, stderr)
    } else if git_own_lines(&lower).any(tells_of_no_answer) {
        TrunkError::new(Code::RemoteUnreachable, stderr)
    } else if git_own_lines(&lower).any(tells_of_no_repository) {
        TrunkError::new(Code::RemoteNotFound, stderr)
    } else if git_own_lines(&lower)
        .any(|line| line == "fatal: not possible to fast-forward, aborting.")
    {
        TrunkError::new(Code::NotFastForward, stderr)
    } else if lower.contains("non-fast-forward") || lower.contains("fetch first") {
        TrunkError::new(Code::NonFastForward, stderr)
    } else if git_own_lines(&lower).any(|line| line.contains("(already exists)")) {
        TrunkError::new(Code::TagExists, stderr)
    } else if lower.contains("no upstream")
        || lower.contains("has no upstream branch")
        || git_own_lines(&lower).any(tells_of_nowhere_to_go)
    {
        TrunkError::new(Code::NoUpstream, stderr)
    } else if git_own_lines(&lower).any(|line| line.contains("you are not currently on a branch")) {
        TrunkError::new(Code::NotOnABranch, stderr)
    } else {
        TrunkError::new(Code::RemoteError, stderr)
    }
}

/// The line's start tells ssh and git from a hook on this machine, which prints beside
/// them and may have found no answer from a server of its own.
fn tells_of_no_answer(line: &str) -> bool {
    let from_ssh_or_git = line.starts_with("ssh: ") || line.starts_with("fatal: ");

    from_ssh_or_git && (line.contains("could not resolve host") || line.contains("connect to "))
}

fn tells_of_no_repository(line: &str) -> bool {
    line.starts_with("error: repository not found")
        || (line.starts_with("fatal: repository '") && line.ends_with("' not found"))
        || (line.starts_with("fatal: '")
            && line.ends_with("' does not appear to be a git repository"))
}

fn tells_of_nowhere_to_go(line: &str) -> bool {
    line == "fatal: no configured push destination."
        || line == "there is no tracking information for the current branch."
}

/// Scoping a phrase to git's own lines keeps a hook that prints it from deciding the
/// classification: "permission denied" in a hook's reason would hide that reason behind a
/// credentials banner, and a lease marker would turn an ordinary divergence into a
/// refusal and withhold the force-push remedy.
fn git_own_lines(lower: &str) -> impl Iterator<Item = &str> {
    lower
        .lines()
        .filter(|line| !line.trim_start().starts_with("remote:"))
}

#[cfg(test)]
mod tests;
