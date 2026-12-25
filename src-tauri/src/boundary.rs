use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Duration;

use trunk_git::error::{Code, TrunkError};
use trunk_git::history_start::HistoryStart;
use trunk_git::setting;

use crate::shell_env;
use crate::user_git::{UserGit, refusal};

pub(crate) struct Boundary {
    dir: PathBuf,
    /// A partial clone, where git would fetch a missing object and must not.
    partial_clone: bool,
    start: HistoryStart,
}

impl Boundary {
    pub(crate) async fn reading(dir: &Path, start: &HistoryStart) -> Result<Self, TrunkError> {
        let (dir, start) = (dir.to_path_buf(), start.clone());

        off_the_runtime(move || {
            // The first git waits here for the login shell's PATH, not where it is built.
            shell_env::system_path();

            Ok(Self {
                partial_clone: is_partial_clone(&dir)?,
                dir,
                start,
            })
        })
        .await
    }

    /// The user's git in the repository, reading each path as written, never
    /// fetching, and reading each object as stored. libgit2, which reads the text
    /// the line origin numbers and the history Trunk's graph draws, applies no
    /// replace refs.
    #[must_use]
    pub(crate) fn git(&self) -> UserGit {
        let mut git = UserGit::in_dir(&self.dir);
        git.args(["--literal-pathspecs", "--no-replace-objects"]);
        if self.partial_clone {
            git.arg("--no-lazy-fetch");
        }
        git
    }

    /// Git's refusal in `output` under `code`. In a partial clone it is
    /// `needs_newer_git` where git does not know the flag that stops it fetching,
    /// and `not_downloaded` where git needed an object the clone has not fetched.
    /// Git words that last case differently in each command and each language, so
    /// it is read from the ids git names. Blame names no id when the start's own
    /// file is missing and says the path is not in the commit, so that file is
    /// looked up too.
    #[must_use]
    pub(crate) fn refusal_of(&self, output: &Output, code: Code) -> TrunkError {
        let reason = refusal(output);
        if self.partial_clone && reason.contains("no-lazy-fetch") {
            return TrunkError::new(
                Code::NeedsNewerGit,
                "History in this partial clone needs a newer git, one that runs without fetching.",
            );
        }

        if self.partial_clone && (self.names_a_missing_object(&reason) || self.lacks_start()) {
            return TrunkError::new(
                Code::NotDownloaded,
                "This clone has not downloaded what this history needs, and Trunk does not fetch it.",
            );
        }

        TrunkError::new(code, reason)
    }

    fn names_a_missing_object(&self, reason: &str) -> bool {
        let Ok(repo) = git2::Repository::open(&self.dir) else {
            return false;
        };

        let Ok(odb) = repo.odb() else {
            return false;
        };

        reason
            .split(|c: char| !c.is_ascii_hexdigit())
            .filter(|word| word.len() == 40 || word.len() == 64)
            .filter_map(|word| git2::Oid::from_str(word).ok())
            .any(|id| !odb.exists(id))
    }

    /// Whether the start's file is a blob this repository does not hold. A start
    /// libgit2 cannot look up says nothing either way, and git's reason stands.
    fn lacks_start(&self) -> bool {
        let lookup = || -> Result<bool, TrunkError> {
            let repo = git2::Repository::open(&self.dir)?;
            let tree = repo.find_commit(self.start.commit.oid())?.tree()?;
            let path = trunk_git::git_path::git_path(&self.start.path)?;
            let Some(entry) = trunk_git::tree_entry::at(&tree, path)? else {
                return Ok(false);
            };

            Ok(entry.kind() == Some(git2::ObjectType::Blob) && !repo.odb()?.exists(entry.id()))
        };
        lookup().unwrap_or(false)
    }
}

/// Git marks each remote a partial clone fetches from as a promisor. libgit2 will not
/// open a repository that also names `extensions.partialClone`.
fn is_partial_clone(dir: &Path) -> Result<bool, TrunkError> {
    let config = git2::Repository::open(dir)?.config()?.snapshot()?;
    let mut promisors = config.entries(Some(r"remote\..*\.promisor"))?;
    let mut partial_clone = false;
    while let Some(entry) = promisors.next() {
        partial_clone |= git2::Config::parse_bool(setting::value_of(entry?)?)?;
    }

    Ok(partial_clone)
}

/// Runs `work`, which opens a repository or reads a file, where it holds up no other task.
pub(crate) async fn off_the_runtime<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, TrunkError> + Send + 'static,
) -> Result<T, TrunkError> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| TrunkError::new(Code::SpawnError, error.to_string()))?
}

#[derive(Clone, Copy)]
pub(crate) struct ReadCommand {
    pub name: &'static str,
    pub failed: Code,
    pub timed_out: Code,
}

const DEADLINE: Duration = Duration::from_secs(10);

impl ReadCommand {
    /// Runs `git` to its end, whether or not it succeeds.
    pub(crate) async fn run(self, git: UserGit) -> Result<Output, TrunkError> {
        let failed = |error: std::io::Error| TrunkError::new(self.failed, error.to_string());

        git.spawn()
            .map_err(failed)?
            .wait_bounded(DEADLINE)
            .await
            .map_err(|error| match error.kind() {
                ErrorKind::TimedOut => TrunkError::new(
                    self.timed_out,
                    format!(
                        "{} ran past {} seconds and was stopped.",
                        self.name,
                        DEADLINE.as_secs()
                    ),
                ),
                _ => failed(error),
            })
    }
}

#[cfg(test)]
pub(crate) mod testing;

#[cfg(test)]
mod tests;
