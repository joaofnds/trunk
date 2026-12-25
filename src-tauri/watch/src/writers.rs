use std::path::PathBuf;

use git2::Repository;
use trunk_git::write_gate::{self, GateKey};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Writer {
    Nobody,
    Git,
    /// A writer in this app holds the repository, such as a pull running git. Its
    /// writes are shown once it ends rather than halfway through. No patience
    /// bounds this wait, so while a git run that never ends holds the repository,
    /// such as one whose commit hook hangs, no change is shown.
    App,
}

pub(crate) struct Writers {
    index_lock: PathBuf,
    gate: GateKey,
}

impl Writers {
    #[must_use]
    pub(crate) fn of(repo: &Repository) -> Self {
        Self {
            index_lock: repo.path().join("index.lock"),
            gate: GateKey::of(repo),
        }
    }

    /// Who is writing the repository now. The app is named over the index lock,
    /// which its own git run takes.
    #[must_use]
    pub(crate) fn current(&self) -> Writer {
        if write_gate::is_held(&self.gate) {
            Writer::App
        } else if self.index_lock.exists() {
            Writer::Git
        } else {
            Writer::Nobody
        }
    }
}

#[cfg(test)]
mod tests;
