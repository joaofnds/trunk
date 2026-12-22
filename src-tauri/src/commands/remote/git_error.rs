use trunk_git::error::TrunkError;

/// Classifies git stderr output into structured error codes.
#[must_use]
pub fn classify_git_error(stderr: &str) -> TrunkError {
    let lower = stderr.to_lowercase();

    if git_own_lines(&lower).any(|line| {
        line.contains("authentication failed")
            || line.contains("permission denied")
            || line.contains("host key verification failed")
    }) {
        TrunkError::new("auth_failure", stderr)
    } else if lower.contains("remote rejected") || lower.contains("hook declined") {
        // Its own kind, so the user is not offered a force push, which a decline
        // refuses again.
        TrunkError::new("push_declined", stderr)
    } else if git_own_lines(&lower).any(|line| {
        line.contains("remote ref updated since checkout") || line.contains("stale info")
    }) {
        TrunkError::new("push_lease_refused", stderr)
    } else if lower.contains("non-fast-forward") || lower.contains("fetch first") {
        TrunkError::new("non_fast_forward", stderr)
    } else if git_own_lines(&lower).any(|line| line.contains("(already exists)")) {
        TrunkError::new("tag_exists", stderr)
    } else if lower.contains("no upstream") || lower.contains("has no upstream branch") {
        TrunkError::new("no_upstream", stderr)
    } else {
        TrunkError::new("remote_error", stderr)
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
