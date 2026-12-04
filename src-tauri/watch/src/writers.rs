//! Who is midway through writing a worktree.

use std::path::PathBuf;

use git2::Repository;
use trunk_git::write_gate::{self, GateKey};

/// Who is midway through writing the repository when a batch falls due.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Writer {
    Nobody,
    /// A git process holds the index lock. It may be one run outside the app, or one
    /// left behind by a crash.
    Git,
    /// A writer in this app holds the repository, such as a pull running git. Its
    /// writes are shown once it ends rather than halfway through. No patience
    /// bounds this wait, so while a git run that never ends holds the repository,
    /// such as one whose commit hook hangs, no change is shown.
    App,
}

/// Where to look for a writer midway through a worktree.
pub struct Writers {
    index_lock: PathBuf,
    gate: GateKey,
}

impl Writers {
    /// The writers of `repo`'s worktree: git, by the lock it takes on the index, and
    /// this process, by the write gate.
    #[must_use]
    pub fn of(repo: &Repository) -> Self {
        Self {
            index_lock: repo.path().join("index.lock"),
            gate: GateKey::of(repo),
        }
    }

    /// Who is writing the repository now. The app is named over the index lock,
    /// which its own git run takes.
    #[must_use]
    pub fn current(&self) -> Writer {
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
mod tests {
    use git2::Repository;
    use trunk_git::test_repo::fixture;
    use trunk_git::write_gate::wait_for_turn;

    use super::{Writer, Writers};

    #[test]
    fn names_the_app_while_a_turn_on_another_open_of_the_repository_holds_it() {
        let (dir, repo) = fixture();
        let writers = Writers::of(&Repository::open(dir.path()).unwrap());

        let turn = wait_for_turn(&repo);
        let during = writers.current();
        drop(turn);

        assert_eq!((during, writers.current()), (Writer::App, Writer::Nobody));
    }

    #[test]
    fn names_the_app_over_the_index_lock_its_own_git_run_takes() {
        let (_dir, repo) = fixture();
        std::fs::write(repo.path().join("index.lock"), "").unwrap();
        let writers = Writers::of(&repo);

        let turn = wait_for_turn(&repo);
        let during = writers.current();
        drop(turn);

        assert_eq!((during, writers.current()), (Writer::App, Writer::Git));
    }
}
