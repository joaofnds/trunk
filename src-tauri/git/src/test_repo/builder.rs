mod clock;
mod commits;
mod pack;
mod refs;
mod steps;

use std::marker::PhantomData;

use tempfile::TempDir;

pub use steps::RemoteCommit;
use steps::{Build, BuildStep};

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

    #[cfg(unix)]
    pub fn with_executable_file(&mut self, path: &str, content: &str) -> &mut Self {
        self.with_file(path, content);
        self.steps.push(BuildStep::MakeExecutable {
            path: path.to_string(),
        });
        self
    }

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

    /// A merge of `feature` into `main`, stopped because both changed `path`.
    pub fn with_a_conflict_over(&mut self, path: &str) -> &mut Self {
        self.with_two_branches_changing(path)
            .with_conflict("feature")
    }

    /// `feature` and `main` a commit each from the first one, each changing `path` its own
    /// way. HEAD is on `main`.
    pub fn with_two_branches_changing(&mut self, path: &str) -> &mut Self {
        self.with_file(path, "hello")
            .with_commit("Initial commit")
            .with_branch("feature")
            .checkout("feature")
            .with_file(path, "feature content")
            .with_commit("Feature commit")
            .checkout("main")
            .with_file(path, "main content")
            .with_commit("Main commit")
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

    pub fn with_tracking(&mut self, remote: &str, branch: &str) -> &mut Self {
        self.steps.push(BuildStep::Tracking {
            remote: remote.to_string(),
            branch: branch.to_string(),
        });
        self
    }

    pub fn with_pushed(&mut self, remote: &str, branch: &str) -> &mut Self {
        self.steps.push(BuildStep::Pushed {
            remote: remote.to_string(),
            branch: branch.to_string(),
        });
        self
    }

    /// Commits straight into the bare remote, standing in for another clone
    /// pushing to it. Its branch must already exist there: push it first.
    pub fn with_remote_commit(&mut self, commit: RemoteCommit) -> &mut Self {
        self.steps.push(BuildStep::RemoteCommit(commit));
        self
    }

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

#[cfg(test)]
mod tests;
