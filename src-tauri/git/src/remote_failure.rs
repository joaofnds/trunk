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
    } else if lower.contains("non-fast-forward") || lower.contains("fetch first") {
        TrunkError::new(Code::NonFastForward, stderr)
    } else if git_own_lines(&lower).any(|line| line.contains("(already exists)")) {
        TrunkError::new(Code::TagExists, stderr)
    } else if lower.contains("no upstream") || lower.contains("has no upstream branch") {
        TrunkError::new(Code::NoUpstream, stderr)
    } else {
        TrunkError::new(Code::RemoteError, stderr)
    }
}

/// git's own stderr lines, with the ones the remote wrote dropped. Scoping a phrase to
/// these keeps a hook that prints it from deciding the classification: "permission
/// denied" in a hook's reason would hide that reason behind a credentials banner, and a
/// lease marker would turn an ordinary divergence into a refusal and withhold the
/// force-push remedy.
fn git_own_lines(lower: &str) -> impl Iterator<Item = &str> {
    lower
        .lines()
        .filter(|line| !line.trim_start().starts_with("remote:"))
}

#[cfg(test)]
mod tests;
