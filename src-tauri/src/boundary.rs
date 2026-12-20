//! How every git run below the line origin reads the repository, so it reads the
//! text the line origin read (`docs/decisions/2026-12-18-blame-runs-the-git-binary.md`).

use std::path::{Path, PathBuf};

use trunk_git::error::TrunkError;

use crate::user_git::{UserGit, refusal};

/// What a repository needs of each git run below the line origin, and the file the
/// run starts from.
pub struct Boundary {
    dir: PathBuf,
    /// A partial clone, where git would fetch a missing object and must not.
    partial_clone: bool,
    /// The commit and path the run reads first.
    start: (git2::Oid, Vec<u8>),
}

impl Boundary {
    /// The boundary for a run in the repository at `dir` that starts from `path`
    /// in `commit`.
    ///
    /// # Errors
    ///
    /// When libgit2 cannot open the repository at `dir` or read its config.
    pub fn reading(dir: &Path, commit: git2::Oid, path: &[u8]) -> Result<Self, TrunkError> {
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
            start: (commit, path.to_vec()),
        })
    }

    /// The user's git in the repository, reading each path as written, never
    /// fetching, and reading each object as stored. libgit2, which reads the text
    /// the line origin numbers and the history Trunk's graph draws, applies no
    /// replace refs.
    #[must_use]
    pub fn git(&self) -> UserGit {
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
    pub fn refusal_of(&self, output: &std::process::Output, code: &str) -> TrunkError {
        let reason = refusal(output);
        if self.partial_clone && reason.contains("no-lazy-fetch") {
            return TrunkError::new(
                "needs_newer_git",
                "History in this partial clone needs a newer git, one that runs without fetching.",
            );
        }
        if self.partial_clone && (self.names_a_missing_object(&reason) || self.lacks_start()) {
            return TrunkError::new(
                "not_downloaded",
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
        let (commit, path) = &self.start;
        let lookup = || -> Result<bool, TrunkError> {
            let repo = git2::Repository::open(&self.dir)?;
            let entry = repo
                .find_commit(*commit)?
                .tree()?
                .get_path(trunk_git::staging::git_path(path)?)?;
            Ok(entry.kind() == Some(git2::ObjectType::Blob) && !repo.odb()?.exists(entry.id()))
        };
        lookup().unwrap_or(false)
    }
}

#[cfg(test)]
pub mod testing {
    use std::path::Path;

    use crate::user_git::{UserGit, refusal};
    use git2::Repository;

    /// A blob-less partial clone of `source` into `clone`, made by the user's git,
    /// which holds only the blobs its checkout of HEAD needed.
    ///
    /// # Panics
    ///
    /// When `source` is not a repository or git refuses the clone.
    pub fn blobless_clone(source: &Path, clone: &Path) {
        Repository::open(source)
            .unwrap()
            .config()
            .unwrap()
            .set_bool("uploadpack.allowFilter", true)
            .unwrap();
        let output = UserGit::in_dir(clone)
            .args(["clone", "-q", "--filter=blob:none"])
            .arg(format!("file://{}", source.display()))
            .arg(".")
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", refusal(&output));
    }

    /// The id of the blob `revision` of the repository at `dir` holds at `path`,
    /// after asserting the repository has not downloaded it.
    ///
    /// # Panics
    ///
    /// When `revision` names no commit, the commit holds no `path`, or the
    /// repository has downloaded its blob.
    #[must_use]
    pub fn missing_blob(dir: &Path, revision: &str, path: &str) -> git2::Oid {
        let repo = Repository::open(dir).unwrap();
        let blob = repo
            .revparse_single(revision)
            .unwrap()
            .peel_to_commit()
            .unwrap()
            .tree()
            .unwrap()
            .get_path(Path::new(path))
            .unwrap()
            .id();
        assert!(!repo.odb().unwrap().exists(blob));
        blob
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_git_without_the_flag_that_stops_fetching_is_named() {
        let boundary = Boundary {
            dir: PathBuf::from("/nonexistent"),
            partial_clone: true,
            start: (git2::Oid::ZERO_SHA1, b"retry.ts".to_vec()),
        };
        let output = std::process::Output {
            status: std::os::unix::process::ExitStatusExt::from_raw(129 << 8),
            stdout: Vec::new(),
            stderr: b"unknown option: --no-lazy-fetch\n".to_vec(),
        };

        assert_eq!(
            boundary.refusal_of(&output, "blame_error").code,
            "needs_newer_git"
        );
    }

    #[cfg(unix)]
    #[test]
    fn any_other_refusal_keeps_the_callers_code() {
        let boundary = Boundary {
            dir: PathBuf::from("/nonexistent"),
            partial_clone: true,
            start: (git2::Oid::ZERO_SHA1, b"retry.ts".to_vec()),
        };
        let output = std::process::Output {
            status: std::os::unix::process::ExitStatusExt::from_raw(128 << 8),
            stdout: Vec::new(),
            stderr: b"fatal: bad revision\n".to_vec(),
        };

        let error = boundary.refusal_of(&output, "file_history_error");

        assert_eq!(error.code, "file_history_error");
        assert!(error.message.contains("bad revision"), "{}", error.message);
    }
}
