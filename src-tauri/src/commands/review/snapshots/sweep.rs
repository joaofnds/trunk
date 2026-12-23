use std::path::Path;

use trunk_review::reviewdb::{Store, now_secs};
use trunk_review::snapshot_pins;

use crate::state::SweptRepos;

/// Sweep the repository's snapshot pins the first time this process reads its reviews,
/// which is the closest to app start a store opened on first use has.
pub fn sweep_once(store: &Store, repo: &Path, swept: &SweptRepos) {
    if swept.claim(repo) {
        sweep(store, repo);
    }
}

/// Sweep the repository's snapshot pins, reporting a failure to stderr, since the command
/// the sweep rides on has done its own work by then.
pub(in crate::commands::review) fn sweep(store: &Store, repo: &Path) {
    if let Err(error) = snapshot_pins::sweep(store, repo, now_secs()) {
        eprintln!(
            "snapshot pin sweep failed for {}: {}",
            repo.display(),
            error.message
        );
    }
}
