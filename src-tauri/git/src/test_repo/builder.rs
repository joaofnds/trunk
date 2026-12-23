//! A repository described one step at a time and built with a clock of its own, so two builds
//! of one description hold the same commits.

mod clock;
mod commits;
mod pack;
mod refs;
mod steps;

use std::marker::PhantomData;

use tempfile::TempDir;

use steps::{Build, BuildStep, RemoteCommit};

/// The steps a repository is built from. `build` hands its directory over as a `T`, which is
/// the type a suite holds its repositories in.
pub struct RepositoryBuilder<T = TempDir> {
    steps: Vec<BuildStep>,
    packed: bool,
    built: PhantomData<fn() -> T>,
}

impl<T: From<TempDir>> Default for RepositoryBuilder<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: From<TempDir>> RepositoryBuilder<T> {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            steps: Vec::new(),
            packed: false,
            built: PhantomData,
        }
    }

    /// Keep the objects `build` writes in memory and write them to disk as one pack at
    /// the end, instead of one loose file each.
    pub const fn packed(&mut self) -> &mut Self {
        self.packed = true;
        self
    }

    pub fn with_file(&mut self, path: &str, content: &str) -> &mut Self {
        self.with_binary_file(path, content.as_bytes())
    }

    pub fn with_binary_file(&mut self, path: &str, content: &[u8]) -> &mut Self {
        self.steps.push(BuildStep::WriteFile {
            path: path.to_string(),
            content: content.to_vec(),
        });
        self
    }

    /// A file with its executable bits set, so the next commit records it as 100755.
    #[cfg(unix)]
    pub fn with_executable_file(&mut self, path: &str, content: &str) -> &mut Self {
        self.with_file(path, content);
        self.steps.push(BuildStep::MakeExecutable {
            path: path.to_string(),
        });
        self
    }

    /// Delete a tracked file from the workdir and the index, so the next commit
    /// records the removal. Paired with `with_file` under a new name, this is how
    /// a fixture states a rename that git must detect by content similarity.
    pub fn with_removed_file(&mut self, path: &str) -> &mut Self {
        self.steps.push(BuildStep::RemoveFile {
            path: path.to_string(),
        });
        self
    }

    pub fn with_commit(&mut self, message: &str) -> &mut Self {
        self.steps.push(BuildStep::Commit {
            message: message.to_string(),
            secs: None,
        });
        self
    }

    /// A commit at the timestamp the caller names, leaving the day-spacing clock
    /// `with_commit` reads exactly where it was.
    pub fn with_commit_at(&mut self, message: &str, secs: i64) -> &mut Self {
        self.steps.push(BuildStep::Commit {
            message: message.to_string(),
            secs: Some(secs),
        });
        self
    }

    pub fn with_branch(&mut self, name: &str) -> &mut Self {
        self.steps.push(BuildStep::Branch {
            name: name.to_string(),
        });
        self
    }

    pub fn checkout(&mut self, name: &str) -> &mut Self {
        self.steps.push(BuildStep::Checkout {
            name: name.to_string(),
        });
        self
    }

    pub fn merge(&mut self, branch: &str) -> &mut Self {
        self.steps.push(BuildStep::Merge {
            branch: branch.to_string(),
        });
        self
    }

    pub fn with_conflict(&mut self, branch: &str) -> &mut Self {
        self.steps.push(BuildStep::Conflict {
            branch: branch.to_string(),
        });
        self
    }

    pub fn with_tag(&mut self, name: &str) -> &mut Self {
        self.steps.push(BuildStep::Tag {
            name: name.to_string(),
        });
        self
    }

    pub fn with_stash(&mut self, message: Option<&str>) -> &mut Self {
        self.steps.push(BuildStep::Stash {
            message: message.map(std::string::ToString::to_string),
        });
        self
    }

    pub fn with_remote(&mut self, name: &str) -> &mut Self {
        self.steps.push(BuildStep::Remote {
            name: name.to_string(),
        });
        self
    }

    /// Points `branch` at `remote`, which `with_remote` deliberately leaves
    /// unconfigured, so a bare `git pull`/`git push` has a target.
    pub fn with_tracking(&mut self, remote: &str, branch: &str) -> &mut Self {
        self.steps.push(BuildStep::Tracking {
            remote: remote.to_string(),
            branch: branch.to_string(),
        });
        self
    }

    /// Publishes `branch` to `remote` and points the tracking ref at it, standing
    /// in for the clone the repository would have come from.
    pub fn with_pushed(&mut self, remote: &str, branch: &str) -> &mut Self {
        self.steps.push(BuildStep::Pushed {
            remote: remote.to_string(),
            branch: branch.to_string(),
        });
        self
    }

    /// Commits straight into the bare remote, standing in for another clone
    /// pushing to it. `branch` must already exist there: push it first.
    pub fn with_remote_commit(
        &mut self,
        remote: &str,
        branch: &str,
        path: &str,
        content: &str,
        message: &str,
    ) -> &mut Self {
        self.steps.push(BuildStep::RemoteCommit(RemoteCommit {
            remote: remote.to_string(),
            branch: branch.to_string(),
            path: path.to_string(),
            content: content.to_string(),
            message: message.to_string(),
        }));
        self
    }

    /// Builds the repository in a directory removed when it drops.
    ///
    /// # Panics
    ///
    /// When a step fails, or a packed build holds a conflict.
    #[must_use]
    pub fn build(&self) -> T {
        let holds_conflict = self
            .steps
            .iter()
            .any(|step| matches!(step, BuildStep::Conflict { .. }));
        assert!(
            !(self.packed && holds_conflict),
            "a packed build cannot hold a conflict: its index names blobs no commit reaches"
        );

        let dir = tempfile::tempdir().expect("failed to create tempdir");
        let mut build = Build::start(dir.path());
        let memory_odb = self.packed.then(|| git2::Odb::new().unwrap());
        let mempack = memory_odb
            .as_ref()
            .map(|odb| pack::keep_new_objects_in_memory(build.repository(), odb));

        for step in &self.steps {
            build.run(step);
        }
        let repo = build.finish();

        match mempack {
            Some(mempack) => pack::write_as_one_pack(repo, dir.path(), &mempack),
            None => drop(repo),
        }

        T::from(dir)
    }
}
