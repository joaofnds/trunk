mod clock;
mod commits;
mod refs;
mod steps;

use std::marker::PhantomData;

use tempfile::TempDir;
use trunk_fixtures::one_pack::in_one_pack;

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

    /// `main` a commit ahead of `origin/main` and one behind it. Upstream put a line above the
    /// three `path` had, and the local commit, the one HEAD is on, put a fourth below them.
    pub fn with_a_commit_behind_upstream(&mut self, path: &str) -> &mut Self {
        self.with_file(path, "one\ntwo\nthree\n")
            .with_commit("base")
            .with_remote("origin")
            .with_pushed("origin", "main")
            .with_tracking("origin", "main")
            .with_remote_commit(RemoteCommit {
                remote: "origin".into(),
                branch: "main".into(),
                path: path.into(),
                content: "zero\none\ntwo\nthree\n".into(),
                message: "upstream adds zero".into(),
            })
            .with_file(path, "one\ntwo\nthree\nfour\n")
            .with_commit("local adds four")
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
    /// When a step fails, or a packed build leaves the index or a ref naming an object no
    /// commit reaches.
    #[must_use]
    pub fn build(&self) -> T {
        let dir = tempfile::tempdir().expect("failed to create tempdir");
        let mut build = Build::start(dir.path());

        if self.packed {
            in_one_pack(&mut build, Build::repository, |build| {
                build.run_all(&self.steps);
            });
        } else {
            build.run_all(&self.steps);
        }

        drop(build);
        T::from(dir)
    }
}

#[cfg(test)]
mod tests;
