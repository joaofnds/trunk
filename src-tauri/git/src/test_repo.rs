mod assertions;
#[cfg(test)]
mod branch_settings;
mod builder;
mod commits;
#[cfg(all(test, unix))]
mod failing_hook;
#[cfg(unix)]
mod fifo;
mod git;
#[cfg(all(test, unix))]
mod held_branch;
#[cfg(test)]
pub(crate) mod histories;
#[cfg(unix)]
mod hooks;
mod ignored_output;
#[cfg(all(test, unix))]
pub(crate) mod interrupted;
mod linked_worktrees;
#[cfg(test)]
mod locks;
#[cfg(all(test, unix))]
pub(crate) mod lookalikes;
#[cfg(all(test, target_os = "macos"))]
mod open_editor;
mod other_writer;
#[cfg(unix)]
mod program;
#[cfg(test)]
mod remotes;
mod repository;
#[cfg(test)]
mod session;
#[cfg(all(test, unix))]
mod signing;
mod staged;
#[cfg(test)]
pub(crate) mod stops;
#[cfg(test)]
mod submodules;
mod waiting;
#[cfg(test)]
mod worktree_records;

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use git2::build::CheckoutBuilder;
use git2::{IndexEntry, IndexEntryExtendedFlag, Oid, Repository};
use tempfile::TempDir;

#[cfg(test)]
pub(crate) use assertions::code;
#[cfg(test)]
pub(crate) use branch_settings::settings;
pub use builder::{RemoteCommit, RepositoryBuilder};
pub(crate) use commits::commit_tree;
pub use commits::{by, commit_beside, commit_files, commit_files_as, commit_index, head_commit};
#[cfg(all(test, unix))]
pub(crate) use failing_hook::told_of_the_failed_hook;
#[cfg(unix)]
pub use fifo::make_fifo;
pub use git::git;
#[cfg(test)]
pub(crate) use git::git_that_stops;
#[cfg(all(test, unix))]
pub(crate) use held_branch::HeldBranch;
#[cfg(unix)]
pub use hooks::{LeftRunning, PausedHook, RecordingMergeDriver};
pub use ignored_output::ignoring_target;
#[cfg(all(test, target_os = "macos"))]
pub(crate) use open_editor::OpenEditor;
#[cfg(test)]
pub(crate) use other_writer::{commit_what_is_staged, stage_path, unstage_everything};
#[cfg(unix)]
pub use program::write_program;
#[cfg(test)]
pub(crate) use remotes::set_a_remote_that_will_not_load;
pub use repository::TestRepository;
#[cfg(test)]
pub(crate) use session::Session;
pub use staged::staged_text;
#[cfg(test)]
pub(crate) use staged::{ChangedPaths, staged_bytes};
pub use waiting::{DEADLINE, before_the_deadline};
#[cfg(test)]
pub(crate) use worktree_records::branch_checked_out_in;

#[cfg(test)]
use crate::branch_name::BranchName;
use crate::index_entry::index_entry;
use crate::status::{Change, ChangedFile};

/// # Panics
///
/// When the temporary directory or a write to it fails.
#[must_use]
pub fn fixture() -> (TempDir, Repository) {
    let dir = TempDir::new().unwrap();
    let repo = Repository::init(dir.path()).unwrap();

    (dir, repo)
}

/// An empty repository whose index holds `content` at `path`, as the file on disk does.
///
/// # Panics
///
/// When the repository or the file cannot be written.
#[must_use]
pub fn fixture_with_a_staged_file(path: &str, content: &str) -> (TempDir, Repository) {
    let (dir, repo) = fixture();
    let file = dir.path().join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, content).unwrap();

    let mut index = repo.index().unwrap();
    index.add_path(Path::new(path)).unwrap();
    index.write().unwrap();
    drop(index);

    (dir, repo)
}

/// Writes `lines` at the end of the repository's own configuration, as a hand edit
/// does, since git2 cannot write a setting with no value or one that is not UTF-8.
///
/// # Panics
///
/// When the configuration cannot be read or written.
pub fn add_to_config(repo: &Repository, lines: impl AsRef<[u8]>) {
    let path = repo.commondir().join("config");
    let mut contents = fs::read(&path).unwrap();
    contents.extend_from_slice(lines.as_ref());
    fs::write(&path, contents).unwrap();
}

/// Removes the loose object `oid`, as pruning one still in use leaves it. What `repo`
/// already read stays in its memory, so open the repository again to find it gone.
///
/// # Panics
///
/// When the repository holds no loose object `oid`.
pub fn delete_loose_object(repo: &Repository, oid: Oid) {
    let hex = oid.to_string();
    let (directory, file) = hex.split_at(2);
    let loose = repo.commondir().join("objects").join(directory).join(file);
    fs::remove_file(&loose).unwrap_or_else(|e| panic!("removing {}: {e}", loose.display()));
}

#[cfg(unix)]
pub(crate) fn make_executable(path: &Path) {
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(test)]
pub(crate) fn keep_git_files(repo: &Repository, files: &[(&str, &str)]) {
    for (name, contents) in files {
        let file = repo.path().join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, contents).unwrap();
    }
}

#[cfg(test)]
pub(crate) fn keep_an_unreadable_git_file(repo: &Repository, name: &str) {
    fs::create_dir_all(repo.path().join(name)).unwrap();
}

/// A merge in progress where ours renamed `f` to `g` and theirs changed line 5 of
/// `f`, so the index holds theirs's line in `g`. Returns ours, then theirs.
///
/// # Panics
///
/// When a commit or the merge fails.
#[must_use]
pub fn merging_into_a_rename(repo: &Repository) -> (Oid, Oid) {
    commit_files_as(
        repo,
        &[("f", Some("1\n2\n3\n4\n5\n6\n"))],
        &by("Mia", 100),
        "One",
    );
    let base = head_commit(repo);
    commit_files_as(
        repo,
        &[("f", Some("1\n2\n3\n4\nTHEIRS\n6\n"))],
        &by("Leo", 200),
        "Theirs",
    );
    let theirs = head_commit(repo);
    repo.reset(
        repo.find_commit(base).unwrap().as_object(),
        git2::ResetType::Hard,
        None,
    )
    .unwrap();
    commit_files_as(
        repo,
        &[("f", None), ("g", Some("1\n2\n3\n4\n5\n6\n"))],
        &by("Mia", 300),
        "Rename",
    );
    let ours = head_commit(repo);
    let theirs_commit = repo.find_annotated_commit(theirs).unwrap();
    repo.merge(
        &[&theirs_commit],
        None,
        Some(CheckoutBuilder::new().force()),
    )
    .unwrap();

    (ours, theirs)
}

/// # Panics
///
/// When HEAD names no commit with a parent, or a write fails.
#[cfg(unix)]
#[must_use]
pub fn signed_head_shown_in_log(repo: &Repository) -> Oid {
    let unsigned = repo.find_commit(head_commit(repo)).unwrap();
    let content = repo
        .commit_create_buffer(
            &unsigned.author(),
            &unsigned.committer(),
            unsigned.message().unwrap(),
            &unsigned.tree().unwrap(),
            &[&unsigned.parent(0).unwrap()],
        )
        .unwrap();
    let signed = repo
        .commit_signed(
            content.as_str().unwrap(),
            "-----BEGIN PGP SIGNATURE-----\n\nsigned\n-----END PGP SIGNATURE-----",
            None,
        )
        .unwrap();

    let gpg = repo.workdir().unwrap().join("gpg");
    fs::write(&gpg, "#!/bin/sh\necho 'gpg: Good signature' >&2\n").unwrap();
    fs::set_permissions(&gpg, fs::Permissions::from_mode(0o755)).unwrap();
    let mut config = repo.config().unwrap();
    config.set_bool("log.showSignature", true).unwrap();
    config
        .set_str("gpg.program", gpg.to_str().unwrap())
        .unwrap();

    signed
}

/// Writes refs at `target` straight into `packed-refs`, so their names can hold bytes that
/// are not UTF-8, which neither git2's API nor a macOS file name accepts.
#[cfg(test)]
pub(crate) fn pack_refs(repo: &Repository, names: &[&[u8]], target: Oid) {
    let mut lines = Vec::new();
    for name in names {
        lines.extend_from_slice(format!("{target} ").as_bytes());
        lines.extend_from_slice(name);
        lines.push(b'\n');
    }
    fs::write(repo.path().join("packed-refs"), lines).unwrap();
}

/// Writes `name` in the working tree and stages nothing.
#[cfg(test)]
pub(crate) fn write_file(repo: &Repository, name: &str, contents: impl AsRef<[u8]>) {
    fs::write(repo.workdir().unwrap().join(name), contents).unwrap();
}

/// # Panics
///
/// When the temporary directory or a write to it fails.
pub fn stage(repo: &Repository, files: &[(&str, &str)]) {
    let workdir = repo.workdir().unwrap();
    let mut index = repo.index().unwrap();
    for &(name, contents) in files {
        fs::write(workdir.join(name), contents).unwrap();
        index.add_path(Path::new(name)).unwrap();
    }
    index.write().unwrap();
}

/// # Panics
///
/// When the temporary directory or a write to it fails.
pub fn stage_move(repo: &Repository, from: &str, to: &str) {
    let workdir = repo.workdir().unwrap();
    fs::rename(workdir.join(from), workdir.join(to)).unwrap();
    let mut index = repo.index().unwrap();
    index.remove_path(Path::new(from)).unwrap();
    index.add_path(Path::new(to)).unwrap();
    index.write().unwrap();
}

/// # Panics
///
/// When the file is not there or a write fails.
#[cfg(test)]
pub(crate) fn stage_removal(repo: &Repository, name: &str) {
    fs::remove_file(repo.workdir().unwrap().join(name)).unwrap();
    let mut index = repo.index().unwrap();
    index.remove_path(Path::new(name)).unwrap();
    index.write().unwrap();
}

pub(crate) fn skip_worktree(repo: &Repository, name: &str) {
    rewrite_entry(repo, name, |entry| {
        entry.flags_extended |= IndexEntryExtendedFlag::SKIP_WORKTREE.bits();
    });
}

/// # Panics
///
/// When the index will not read or write, or the file is not there.
pub fn leave_out(repo: &Repository, name: &str) {
    skip_worktree(repo, name);
    fs::remove_file(repo.workdir().unwrap().join(name)).unwrap();
}

/// Stages the name alone, as `git add -N` does.
///
/// # Panics
///
/// When the index will not read or write.
pub fn mark_intent_to_add(repo: &Repository, name: &str) {
    let mut entry = index_entry(name.as_bytes(), repo.blob(b"").unwrap(), 0o100_644);
    entry.flags_extended |= IndexEntryExtendedFlag::INTENT_TO_ADD.bits();
    let mut index = repo.index().unwrap();
    index.add(&entry).unwrap();
    index.write().unwrap();
}

fn rewrite_entry(repo: &Repository, name: &str, change: impl FnOnce(&mut IndexEntry)) {
    let mut index = repo.index().unwrap();
    let mut entry = index.get_path(Path::new(name), 0).unwrap();
    change(&mut entry);
    index.add(&entry).unwrap();
    index.write().unwrap();
}

/// # Panics
///
/// When the temporary directory or a write to it fails.
pub fn conflict(repo: &Repository, name: &str, [base, ours, theirs]: [&str; 3]) {
    commit_files(repo, &[(name, Some(base))]);
    let base = head_commit(repo);
    let branch = repo.head().unwrap().name().unwrap().to_owned();
    commit_files(repo, &[(name, Some(ours))]);

    repo.set_head_detached(base).unwrap();
    repo.checkout_head(Some(CheckoutBuilder::new().force()))
        .unwrap();
    commit_files(repo, &[(name, Some(theirs))]);
    let theirs = head_commit(repo);
    repo.set_head(&branch).unwrap();
    repo.checkout_head(Some(CheckoutBuilder::new().force()))
        .unwrap();

    let theirs = repo.find_annotated_commit(theirs).unwrap();
    repo.merge(&[&theirs], None, None).unwrap();
}

#[cfg(test)]
pub(crate) fn branch(name: &str) -> BranchName {
    name.parse().unwrap()
}

#[must_use]
pub fn file(path: &str, change: Change) -> ChangedFile {
    ChangedFile {
        path: path.into(),
        old_path: None,
        change,
    }
}

/// # Panics
///
/// When the temporary directory or a write to it fails.
pub fn replace_with_a_directory(repo: &Repository, name: &str) {
    let item = repo.workdir().unwrap().join(name);
    fs::remove_file(&item).unwrap();
    fs::create_dir(&item).unwrap();
    fs::write(item.join("nested"), "new\n").unwrap();
}

/// # Panics
///
/// When the temporary directory or a write to it fails.
#[cfg(unix)]
pub fn replace_with_a_link(repo: &Repository, name: &str, target: &str) {
    let item = repo.workdir().unwrap().join(name);
    fs::remove_file(&item).unwrap();
    std::os::unix::fs::symlink(target, item).unwrap();
}

/// # Panics
///
/// When the temporary directory or a write to it fails.
#[cfg(unix)]
pub fn stage_link(repo: &Repository, name: &str, target: &str) {
    replace_with_a_link(repo, name, target);
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(name)).unwrap();
    index.write().unwrap();
}

/// Holds `path` at `mode` until it drops, then gives it back `restored`, so the fixture
/// can remove the directory whatever the test asserted.
#[cfg(all(test, unix))]
pub(crate) struct HeldMode<'a> {
    path: &'a Path,
    restored: u32,
}

#[cfg(all(test, unix))]
impl<'a> HeldMode<'a> {
    pub(crate) fn new(path: &'a Path, mode: u32, restored: u32) -> Self {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();

        Self { path, restored }
    }
}

#[cfg(all(test, unix))]
impl Drop for HeldMode<'_> {
    fn drop(&mut self) {
        fs::set_permissions(self.path, fs::Permissions::from_mode(self.restored)).unwrap();
    }
}

/// Makes `path` a file that reports no size however much it gives, as `/dev/zero` does.
///
/// # Panics
///
/// When the system will not make it.
#[cfg(unix)]
pub fn make_unsized(path: &Path) {
    make_fifo(path);
}

/// Gives `text` to the next reader of a file [`make_unsized`] made. Joining the thread waits
/// for that reader.
#[cfg(unix)]
#[must_use]
pub fn give_next_reader(path: &Path, text: &'static str) -> std::thread::JoinHandle<()> {
    let path = path.to_owned();

    std::thread::spawn(move || {
        // A reader that stops at the reported size closes the file before the text comes.
        let _ = fs::write(path, text);
    })
}

#[cfg(all(test, unix))]
mod tests;
