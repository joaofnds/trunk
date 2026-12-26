use std::path::Path;
use std::sync::mpsc::channel;
use std::{fs, thread};

use git2::Repository;

#[cfg(all(test, unix))]
use super::PausedHook;
use super::by;
use super::repository::TestRepository;
use crate::error::TrunkError;
use crate::write_gate;

impl TestRepository {
    /// # Errors
    ///
    /// What `act` answers.
    ///
    /// # Panics
    ///
    /// When the other writer fails, or `act` panics.
    pub fn act_while_another_writer_stages<T: Send>(
        &self,
        file_path: &str,
        act: impl FnOnce() -> Result<T, TrunkError> + Send,
    ) -> Result<T, TrunkError> {
        fs::write(self.repo_path().join(file_path), file_path).unwrap();

        self.act_while_another_writer(
            |repo| {
                let mut index = repo.index().unwrap();
                index.add_path(Path::new(file_path)).unwrap();
                index
            },
            |_, mut index| index.write().unwrap(),
            act,
        )
    }

    /// Runs `act` while another writer holds the repository, interleaved as two
    /// overlapping commands are: that writer runs `read` before `act` starts, and runs
    /// `write` with what it read once `act` has finished or is waiting for the gate.
    ///
    /// # Errors
    ///
    /// What `act` answers.
    ///
    /// # Panics
    ///
    /// When the other writer fails, or `act` panics.
    pub fn act_while_another_writer<R, T: Send>(
        &self,
        read: impl FnOnce(&mut Repository) -> R,
        write: impl FnOnce(&mut Repository, R),
        act: impl FnOnce() -> Result<T, TrunkError> + Send,
    ) -> Result<T, TrunkError> {
        let mut repo = self.repo();
        let (queued, act_waits_or_ends) = channel();
        let ended = queued.clone();
        write_gate::on_next_wait(&repo, move || queued.send(()).unwrap());

        thread::scope(|scope| {
            let other = write_gate::hold(&mut repo, |repo| {
                let read = read(repo);
                let other = scope.spawn(|| {
                    let acted = act();
                    let _ = ended.send(());
                    acted
                });
                act_waits_or_ends.recv().unwrap();
                write(repo, read);
                Ok(other)
            })
            .expect("the other writer failed");

            other.join().expect("act panicked")
        })
    }

    /// Runs `act`, and has another writer stage `file_path` while `act`'s hook `name` runs,
    /// or as soon after as that writer gets the repository.
    #[cfg(all(test, unix))]
    pub(crate) fn act_while_another_writer_stages_during_the_hook<T: Send>(
        &self,
        name: &str,
        file_path: &str,
        act: impl FnOnce() -> Result<T, TrunkError> + Send,
    ) -> Result<T, TrunkError> {
        self.write(file_path, file_path);
        let mut repo = self.repo();
        let hook = PausedHook::install(self, name);
        let (queued, waits_or_ends) = channel();
        let ended = queued.clone();

        thread::scope(|scope| {
            let acted = scope.spawn(act);
            hook.wait_until_started();
            write_gate::on_next_wait(&repo, move || queued.send(()).unwrap());
            scope.spawn(move || {
                write_gate::hold(&mut repo, |repo| {
                    stage_path(repo, file_path);
                    Ok(())
                })
                .unwrap();
                let _ = ended.send(());
            });
            waits_or_ends.recv().unwrap();
            hook.let_go();

            acted.join().expect("act panicked")
        })
    }

    /// Runs `act`, and has another writer run `write` as soon as `act` first lets the
    /// repository go.
    ///
    /// # Errors
    ///
    /// What `act` answers.
    ///
    /// # Panics
    ///
    /// When the other writer fails.
    pub fn act_then_another_writer_at_release<T>(
        &self,
        write: impl FnOnce(&mut Repository) + Send + 'static,
        act: impl FnOnce() -> Result<T, TrunkError>,
    ) -> Result<T, TrunkError> {
        let path = self.repo_path().to_path_buf();
        write_gate::on_next_release(&self.repo(), move || {
            let mut repo = Repository::open(path).unwrap();
            write_gate::hold(&mut repo, |repo| {
                write(repo);
                Ok(())
            })
            .unwrap();
        });

        act()
    }
}

/// # Panics
///
/// When the index will not read or write.
pub fn stage_path(repo: &Repository, file_path: &str) {
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(file_path)).unwrap();
    index.write().unwrap();
}

/// # Panics
///
/// When HEAD names no commit, or the index will not write.
pub fn unstage_everything(repo: &Repository) {
    let head = repo.head().unwrap().peel_to_tree().unwrap();
    let mut index = repo.index().unwrap();
    index.read_tree(&head).unwrap();
    index.write().unwrap();
}

/// # Panics
///
/// When HEAD names no commit, or a write fails.
pub fn commit_what_is_staged(repo: &Repository) {
    let tree = repo
        .find_tree(repo.index().unwrap().write_tree().unwrap())
        .unwrap();
    let parent = repo.head().unwrap().peel_to_commit().unwrap();
    let writer = by("Leo", 100);
    repo.commit(
        Some("HEAD"),
        &writer,
        &writer,
        "Committed meanwhile",
        &tree,
        &[&parent],
    )
    .unwrap();
}
