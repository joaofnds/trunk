//! How every git run below the line origin reads the repository, so it reads the
//! text the line origin read (`docs/decisions/2026-12-18-blame-runs-the-git-binary.md`).

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Duration;

use trunk_git::error::{Code, TrunkError};
use trunk_git::history_start::HistoryStart;

use crate::user_git::{UserGit, refusal};

/// What a repository needs of each git run below the line origin, and the file the
/// run starts from.
pub(crate) struct Boundary {
    dir: PathBuf,
    /// A partial clone, where git would fetch a missing object and must not.
    partial_clone: bool,
    /// The commit and path the run reads first.
    start: HistoryStart,
}

impl Boundary {
    /// The boundary for a run in the repository at `dir` that starts from `start`.
    ///
    /// # Errors
    ///
    /// When libgit2 cannot open the repository at `dir` or read its config.
    pub(crate) fn reading(dir: &Path, start: &HistoryStart) -> Result<Self, TrunkError> {
        let config = git2::Repository::open(dir)?.config()?.snapshot()?;
        // Git marks each remote a partial clone fetches from as a promisor. libgit2
        // will not open a repository that also names `extensions.partialClone`.
        let mut promisors = config.entries(Some(r"remote\..*\.promisor"))?;
        let mut partial_clone = false;
        while let Some(entry) = promisors.next() {
            partial_clone |=
                git2::Config::parse_bool(entry?.value().unwrap_or("")).unwrap_or(false);
        }

        Ok(Self {
            dir: dir.to_path_buf(),
            partial_clone,
            start: start.clone(),
        })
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

    /// Whether `reason` names an object id this repository does not hold.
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
            let entry = repo
                .find_commit(self.start.commit.oid())?
                .tree()?
                .get_path(trunk_git::git_path::git_path(&self.start.path)?)?;
            Ok(entry.kind() == Some(git2::ObjectType::Blob) && !repo.odb()?.exists(entry.id()))
        };
        lookup().unwrap_or(false)
    }
}

/// A git command that reads history: what its messages call it, and the codes its
/// failures carry.
#[derive(Clone, Copy)]
pub(crate) struct ReadCommand {
    pub name: &'static str,
    pub failed: Code,
    pub timed_out: Code,
}

const DEADLINE: Duration = Duration::from_secs(10);

impl ReadCommand {
    /// Runs `git` to its end, whether or not it succeeds.
    ///
    /// # Errors
    ///
    /// Returns this command's `failed` when git will not start, and `timed_out` when it
    /// runs past its deadline.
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
