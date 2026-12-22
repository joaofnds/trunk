use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use trunk_git::commit::summary;
use trunk_git::error::TrunkError;
use trunk_git::repository::display_git_path;
use trunk_git::staging::git_path;

#[cfg(unix)]
const SYMLINK_MODE: u32 = 0o120_000;
#[cfg(unix)]
const FILE_TYPE_BITS: u32 = 0o170_000;

/// Write a stash of what the index stages over HEAD, then take those changes out of the
/// working tree and the index, leaving every unstaged edit in place.
///
/// The stash entry is written before the worktree is cleaned, so a failure while
/// cleaning leaves the staged work in the entry as well as in the index. Writing the
/// entry last would instead leave it only in the index, over a worktree already
/// reverted, where one ordinary unstage destroys it.
pub(super) fn stash_staged_changes(
    repo: &git2::Repository,
    message: &str,
) -> Result<(), TrunkError> {
    let workdir = repo
        .workdir()
        .ok_or_else(|| TrunkError::new("bare_repo", "Cannot stash in a bare repository"))?;
    let head = born_head(repo)?;
    let head_tree = head.peel_to_tree()?;
    let mut index = repo.index()?;
    let staged_tree = staged_tree(repo, &mut index, &head_tree)?;

    let cleaning = Cleaning {
        repo,
        workdir,
        index: &index,
        head_tree: &head_tree,
    };
    let steps = cleaning.plan()?;
    write_entry(repo, &head, &staged_tree, message)?;
    for step in steps {
        step.carry_out(workdir)
            .map_err(|cause| TrunkError::new("stash_incomplete", incomplete_message(&cause)))?;
    }

    index.read_tree(&head_tree)?;
    Ok(index.write()?)
}

fn born_head(repo: &git2::Repository) -> Result<git2::Reference<'_>, TrunkError> {
    repo.head().map_err(|error| {
        if error.code() == git2::ErrorCode::UnbornBranch {
            return TrunkError::new(
                "unborn_branch",
                "Cannot create a stash before the initial commit.",
            );
        }

        error.into()
    })
}

fn staged_tree<'repo>(
    repo: &'repo git2::Repository,
    index: &mut git2::Index,
    head_tree: &git2::Tree,
) -> Result<git2::Tree<'repo>, TrunkError> {
    if index.has_conflicts() {
        return Err(TrunkError::new(
            "conflicted_index",
            "Cannot stash while there are unresolved merge conflicts. Resolve conflicts first.",
        ));
    }

    let staged = index.write_tree()?;
    if staged == head_tree.id() {
        return Err(TrunkError::new(
            "nothing_to_stash",
            "Nothing to stash. Stage changes first.",
        ));
    }

    Ok(repo.find_tree(staged)?)
}

/// The entry git itself writes: a commit of the worktree over HEAD and a commit of the
/// index. Both hold the staged tree, since that is all this stash takes.
fn write_entry(
    repo: &git2::Repository,
    head: &git2::Reference,
    staged_tree: &git2::Tree,
    message: &str,
) -> Result<(), TrunkError> {
    let head_commit = head.peel_to_commit()?;
    let signature = repo.signature()?;
    let branch = if head.is_branch() {
        head.shorthand().unwrap_or("HEAD")
    } else {
        "HEAD"
    };
    let base = format!(
        "{branch}: {:.7} {}",
        head_commit.id().to_string(),
        summary(&head_commit)
    );
    let title = entry_title(message, branch, &base);

    let commit = |message: String, parents: &[&git2::Commit]| {
        repo.commit(None, &signature, &signature, &message, staged_tree, parents)
    };
    let index_commit = commit(format!("index on {base}\n"), &[&head_commit])?;
    let index_commit = repo.find_commit(index_commit)?;
    let entry = commit(format!("{title}\n"), &[&head_commit, &index_commit])?;

    repo.reference_ensure_log("refs/stash")?;
    repo.reference("refs/stash", entry, true, &title)?;
    Ok(())
}

fn entry_title(message: &str, branch: &str, base: &str) -> String {
    let message = message.trim();
    if message.is_empty() {
        format!("WIP on {base}")
    } else if message.starts_with("On ") || message.starts_with("WIP on ") {
        message.to_owned()
    } else {
        format!("On {branch}: {message}")
    }
}

/// The remedy is deliberately only "fix the cause and stash again": by the time this
/// fires, earlier files in the plan may already be reverted, and their staged content
/// then lives only in the index and this entry. Dropping the entry would put that
/// content one unstage from loss.
fn incomplete_message(cause: &io::Error) -> String {
    format!(
        "The stash was created and holds your staged changes, but the working tree could not be cleaned: {cause}. Your changes are still staged. Fix the cause, then stash again."
    )
}

/// Works out how to take the staged changes out of the working tree, touching nothing.
struct Cleaning<'a> {
    repo: &'a git2::Repository,
    workdir: &'a Path,
    index: &'a git2::Index,
    head_tree: &'a git2::Tree<'a>,
}

impl Cleaning<'_> {
    fn plan(&self) -> Result<Vec<Step>, TrunkError> {
        let mut options = trunk_git::status::dirty_status_options();
        let statuses = self.repo.statuses(Some(&mut options))?;
        let mut steps = Vec::new();
        let mut inseparable = BTreeSet::new();

        for entry in &statuses {
            let status = entry.status();
            if !status.intersects(trunk_git::status::STAGED_BITS) {
                continue;
            }

            let path = git_path(entry.path_bytes())?;
            if !status.intersects(trunk_git::status::UNSTAGED_BITS) {
                steps.push(self.back_to_head(path)?);
            } else if let Some(step) = self.keeping_the_unstaged_edit(path) {
                steps.push(step);
            } else {
                inseparable.insert(display_git_path(entry.path_bytes()).0);
            }
        }

        if inseparable.is_empty() {
            return Ok(steps);
        }

        let files = Vec::from_iter(inseparable).join(", ");
        Err(TrunkError::new(
            "cannot_separate_changes",
            format!(
                "Cannot separate staged and unstaged changes in {files}. Commit or discard the unstaged changes to these files, then stash."
            ),
        ))
    }

    fn back_to_head(&self, path: &Path) -> Result<Step, TrunkError> {
        let entry = match self.head_tree.get_path(path) {
            Ok(entry) => entry,
            Err(error) if error.code() == git2::ErrorCode::NotFound => {
                return Ok(Step::Delete {
                    path: path.to_path_buf(),
                });
            }
            Err(error) => return Err(error.into()),
        };

        let blob = entry
            .to_object(self.repo)?
            .into_blob()
            .map_err(|_| TrunkError::new("git_error", "HEAD tree entry is not a blob"))?;
        Ok(Step::Write {
            path: path.to_path_buf(),
            content: blob.content().to_vec(),
            mode: entry.filemode().cast_unsigned(),
        })
    }

    /// Undoes the staged edit by merging HEAD into the worktree's file with the staged
    /// content as their ancestor. `None` when the two edits overlap, or when one of the
    /// three sides has no such file.
    fn keeping_the_unstaged_edit(&self, path: &Path) -> Option<Step> {
        let staged = self.repo.find_blob(self.index.get_path(path, 0)?.id).ok()?;
        let worktree = std::fs::read(self.workdir.join(path)).ok()?;
        let head_entry = self.head_tree.get_path(path).ok()?;
        let head = head_entry.to_object(self.repo).ok()?.into_blob().ok()?;

        let mut ancestor = git2::MergeFileInput::new();
        ancestor.content(staged.content()).path(path);
        let mut ours = git2::MergeFileInput::new();
        ours.content(&worktree).path(path);
        let mut theirs = git2::MergeFileInput::new();
        theirs.content(head.content()).path(path);

        let merged = git2::merge_file(&ancestor, &ours, &theirs, None).ok()?;
        merged.is_automergeable().then(|| Step::Write {
            path: path.to_path_buf(),
            content: merged.content().to_vec(),
            mode: head_entry.filemode().cast_unsigned(),
        })
    }
}

enum Step {
    Write {
        path: PathBuf,
        content: Vec<u8>,
        mode: u32,
    },
    Delete {
        path: PathBuf,
    },
}

impl Step {
    fn carry_out(self, workdir: &Path) -> io::Result<()> {
        match self {
            Self::Write {
                path,
                content,
                mode,
            } => {
                let target = workdir.join(path);
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                // Removing first is what keeps the write below from following a symlink
                // still sitting here, into a file the plan never named.
                remove_file_or_link(&target)?;
                write_with_mode(&target, &content, mode)
            }
            Self::Delete { path } => {
                let target = workdir.join(path);
                remove_file_or_link(&target)?;
                remove_emptied_folders(&target, workdir);
                Ok(())
            }
        }
    }
}

fn remove_file_or_link(target: &Path) -> io::Result<()> {
    if target.is_symlink() || target.is_file() {
        std::fs::remove_file(target)?;
    }
    Ok(())
}

#[cfg(unix)]
fn write_with_mode(target: &Path, content: &[u8], mode: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    if mode & FILE_TYPE_BITS == SYMLINK_MODE {
        let destination = std::str::from_utf8(content).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "the symlink target is not valid UTF-8",
            )
        })?;
        return std::os::unix::fs::symlink(destination, target);
    }

    std::fs::write(target, content)?;
    std::fs::set_permissions(target, std::fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn write_with_mode(target: &Path, content: &[u8], _mode: u32) -> io::Result<()> {
    std::fs::write(target, content)
}

fn remove_emptied_folders(target: &Path, workdir: &Path) {
    let folders = target
        .ancestors()
        .skip(1)
        .take_while(|folder| *folder != workdir);
    for folder in folders {
        if std::fs::remove_dir(folder).is_err() {
            return;
        }
    }
}
