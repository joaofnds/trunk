use std::path::Path;

use trunk_review::reviewdb::{Store, now_secs};
use trunk_review::snapshot_pins;

use crate::state::SweptRepos;

pub fn sweep_once(store: &Store, repo: &Path, swept: &SweptRepos) {
    if swept.claim(repo) {
        snapshot_pins::sweep_or_report(store, repo, now_secs());
    }
}
