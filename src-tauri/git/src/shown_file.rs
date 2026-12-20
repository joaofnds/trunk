//! The version a view's side shows, with the chain of versions below it.
//!
//! The line origin walks the chain. Each step is a diff a view draws: the index over
//! HEAD and each `MERGE_HEAD`, the working tree over the index, a stash over its
//! base, a review snapshot over its parent.

use std::path::Path;

use git2::{AttrCheckFlags, AttrValue, Delta, ErrorCode, FileMode, ObjectType, Oid, Repository};

use crate::blob_reader::{BoundedRead, is_binary, read_working_tree_bytes_without_links};
use crate::diff::{commit_diff, detect_renames, new_diff_options};
use crate::error::TrunkError;
use crate::line_origin::{
    HistoryStart, MAX_LINES, MAX_TEXT_BYTES, Refusal, UncommittedChange, UncommittedVersion,
    Version, line_count,
};
use crate::working_text::cleaned;

/// What one side of a view displays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShownFile {
    Commit(Oid),
    Head,
    Index,
    WorkingTree,
    Stash(Oid),
    Snapshot(Oid),
}

/// The version `shown` displays at `path`, with every version below it, or why its
/// lines have no origin Trunk can name.
///
/// # Errors
///
/// When the side has no file at `path`, or libgit2 or the file system fails.
pub fn version_of(
    repo: &Repository,
    shown: ShownFile,
    path: &str,
) -> Result<Result<Version, Refusal>, TrunkError> {
    version_within(
        repo,
        shown,
        path,
        Limits {
            bytes: MAX_TEXT_BYTES,
            lines: MAX_LINES,
        },
    )
}

/// The commits `shown` sits on, each with the path `path` pairs with there.
///
/// They are HEAD and each `MERGE_HEAD` for the index and the working tree, a stash's
/// base, a snapshot's parent, or the commit itself. A path the step added is tried as
/// `path`. They are where a file with no lines to follow, or none a commit holds, can
/// still have a history, so paths travel as the bytes git holds.
///
/// # Errors
///
/// When libgit2 cannot read the commits, the index, or the diff between them.
pub fn commits_below(
    repo: &Repository,
    shown: ShownFile,
    path: &[u8],
) -> Result<Vec<(Oid, Vec<u8>)>, TrunkError> {
    let at = |diff: &git2::Diff<'_>, commit: Oid| {
        let paired = diff
            .deltas()
            .filter(|delta| delta.status() != Delta::Deleted)
            .find(|delta| delta.new_file().path_bytes() == Some(path))
            .filter(|delta| !matches!(delta.status(), Delta::Added | Delta::Untracked))
            .and_then(|delta| delta.old_file().path_bytes());
        (commit, paired.unwrap_or(path).to_vec())
    };
    match shown {
        ShownFile::Commit(commit) => Ok(vec![(commit, path.to_vec())]),
        ShownFile::Head => Ok(head_commit(repo)?
            .map(|head| (head, path.to_vec()))
            .into_iter()
            .collect()),
        ShownFile::Index | ShownFile::WorkingTree => {
            let index = repo.index()?;
            let mut below = Vec::new();
            for commit in commits_under_index(repo)? {
                let tree = repo.find_commit(commit)?.tree()?;
                let mut diff = repo.diff_tree_to_index(
                    Some(&tree),
                    Some(&index),
                    Some(&mut new_diff_options()),
                )?;
                detect_renames(&mut diff)?;
                below.push(at(&diff, commit));
            }
            Ok(below)
        }
        ShownFile::Stash(commit) | ShownFile::Snapshot(commit) => {
            let commit = repo.find_commit(commit)?;
            if commit.parent_count() == 0 {
                return Ok(Vec::new());
            }
            let diff = commit_diff(repo, &commit, &mut new_diff_options())?;
            Ok(vec![at(&diff, commit.parent_id(0)?)])
        }
    }
}

/// The largest version the line origin reads, in bytes and in lines.
#[derive(Debug, Clone, Copy)]
struct Limits {
    bytes: u64,
    lines: u32,
}

fn version_within(
    repo: &Repository,
    shown: ShownFile,
    path: &str,
    limits: Limits,
) -> Result<Result<Version, Refusal>, TrunkError> {
    let chains = Chains {
        repo,
        limit: limits.bytes,
    };
    settled(
        chains
            .shown(shown, path)
            .and_then(|version| followable(repo, path, version, &limits)),
    )
}

/// The working tree's `path` as one read found it, or why its lines have no origin
/// Trunk can name.
pub struct WorkingTreeRead {
    /// The bytes the file holds.
    pub bytes: Vec<u8>,
    /// The version the line origin reads from those bytes, in the form Git stores.
    pub version: Version,
}

impl WorkingTreeRead {
    /// Whether the file's bytes hold as many lines as the version Git stores, so a
    /// line of one is the same line of the other.
    #[must_use]
    pub fn lines_agree(&self) -> bool {
        line_count(&self.bytes) == self.version.line_count()
    }
}

/// The working tree's `path`, read once, as its bytes and the version
/// [`version_of`] gives for [`ShownFile::WorkingTree`].
///
/// # Errors
///
/// When the working tree has no file at `path`, or libgit2 or the file system fails.
pub fn working_tree_read(
    repo: &Repository,
    path: &str,
) -> Result<Result<WorkingTreeRead, Refusal>, TrunkError> {
    let limits = Limits {
        bytes: MAX_TEXT_BYTES,
        lines: MAX_LINES,
    };
    let chains = Chains {
        repo,
        limit: limits.bytes,
    };
    settled(chains.working_tree_read(path).and_then(|(bytes, version)| {
        let version = followable(repo, path, version, &limits)?;
        Ok(WorkingTreeRead { bytes, version })
    }))
}

/// `version`, or why the views draw no lines of it.
fn followable(
    repo: &Repository,
    path: &str,
    version: Version,
    limits: &Limits,
) -> Result<Version, Stop> {
    if is_binary_in_the_views(repo, path, &version)? {
        return Err(Stop::Refused(Refusal::Binary));
    }
    if any_version_has_more_lines(&version, limits.lines) {
        return Err(Stop::Refused(Refusal::TooLarge));
    }
    Ok(version)
}

fn settled<T>(built: Result<T, Stop>) -> Result<Result<T, Refusal>, TrunkError> {
    match built {
        Ok(built) => Ok(Ok(built)),
        Err(Stop::Refused(refusal)) => Ok(Err(refusal)),
        Err(Stop::Failed(error)) => Err(error),
    }
}

/// Why building a chain stopped: a refusal to report, or a failure to raise.
enum Stop {
    Refused(Refusal),
    Failed(TrunkError),
}

impl From<Refusal> for Stop {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

impl From<TrunkError> for Stop {
    fn from(error: TrunkError) -> Self {
        Self::Failed(error)
    }
}

impl From<git2::Error> for Stop {
    fn from(error: git2::Error) -> Self {
        Self::Failed(error.into())
    }
}

struct Chains<'r> {
    repo: &'r Repository,
    limit: u64,
}

impl Chains<'_> {
    fn shown(&self, shown: ShownFile, path: &str) -> Result<Version, Stop> {
        match shown {
            ShownFile::Commit(commit) => self.start(commit, path)?.ok_or_else(|| absent(path)),
            ShownFile::Head => {
                let head = head_commit(self.repo)?.ok_or_else(|| absent(path))?;
                self.start(head, path)?.ok_or_else(|| absent(path))
            }
            ShownFile::Index => self.index(path),
            ShownFile::WorkingTree => self.working_tree(path),
            ShownFile::Stash(commit) => self.over_parent(commit, path, UncommittedChange::Stashed),
            ShownFile::Snapshot(commit) => {
                self.over_parent(commit, path, UncommittedChange::KeptByReview)
            }
        }
    }

    /// The history start at `commit` and `path`, or `None` where the commit has no
    /// file there.
    fn start(&self, commit: Oid, path: &str) -> Result<Option<Version>, Stop> {
        let tree = self.repo.find_commit(commit)?.tree()?;
        Ok(self.tree_text(&tree, path)?.map(|text| {
            Version::Start(HistoryStart {
                commit,
                path: path.to_owned(),
                text,
            })
        }))
    }

    fn tree_text(&self, tree: &git2::Tree<'_>, path: &str) -> Result<Option<Vec<u8>>, Stop> {
        let entry = match tree.get_path(Path::new(path)) {
            Ok(entry) => entry,
            Err(error) if error.code() == ErrorCode::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        refuse_special_mode(u32::try_from(entry.filemode()).unwrap_or_default())?;
        if entry.kind() != Some(ObjectType::Blob) {
            return Ok(None);
        }
        self.blob_text(entry.id()).map(Some)
    }

    fn blob_text(&self, id: Oid) -> Result<Vec<u8>, Stop> {
        let (size, _) = self.repo.odb()?.read_header(id)?;
        if size as u64 > self.limit {
            return Err(Refusal::TooLarge.into());
        }
        Ok(self.repo.find_blob(id)?.content().to_vec())
    }

    /// The index's stage-0 text at `path`, or `None` where the index has no entry.
    fn index_text(&self, index: &git2::Index, path: &str) -> Result<Option<Vec<u8>>, Stop> {
        if let Some(entry) = index.get_path(Path::new(path), 0) {
            refuse_special_mode(entry.mode)?;
            return self.blob_text(entry.id).map(Some);
        }
        if is_conflicted(index, path) {
            return Err(Refusal::Conflicted.into());
        }
        Ok(None)
    }

    /// The index over HEAD, then over each commit a merge in progress brings in, all
    /// diffed against the one index read here, as the staged view diffs HEAD.
    fn index(&self, path: &str) -> Result<Version, Stop> {
        let index = self.repo.index()?;
        let text = self.index_text(&index, path)?.ok_or_else(|| absent(path))?;
        let mut below = Vec::new();
        for commit in commits_under_index(self.repo)? {
            let tree = self.repo.find_commit(commit)?.tree()?;
            let mut diff = self.repo.diff_tree_to_index(
                Some(&tree),
                Some(&index),
                Some(&mut new_diff_options()),
            )?;
            detect_renames(&mut diff)?;
            below.extend(self.start_below(&diff, commit, path)?);
        }
        Ok(Version::Uncommitted(UncommittedVersion {
            text,
            change: UncommittedChange::Staged,
            below,
        }))
    }

    fn working_tree(&self, path: &str) -> Result<Version, Stop> {
        self.working_tree_read(path).map(|(_, version)| version)
    }

    /// The working tree's version at `path`, with the bytes it was read from.
    fn working_tree_read(&self, path: &str) -> Result<(Vec<u8>, Version), Stop> {
        let index = self.repo.index()?;
        let entry = index.get_path(Path::new(path), 0);
        if let Some(entry) = &entry {
            match refuse_special_mode(entry.mode) {
                Err(Stop::Refused(Refusal::Symlink)) if self.links_are_plain_files()? => {
                    return Err(Refusal::Symlink.into());
                }
                Err(Stop::Refused(Refusal::Symlink)) => {}
                refused => refused?,
            }
        }
        let bytes = match read_working_tree_bytes_without_links(self.repo, path, self.limit)? {
            BoundedRead::Bytes(bytes) => bytes,
            BoundedRead::OverLimit => return Err(Refusal::TooLarge.into()),
            BoundedRead::Link => return Err(Refusal::Symlink.into()),
        };
        let text = cleaned(self.repo, path, &bytes)?.map_err(Stop::Refused)?;
        let (change, below) = if entry.is_some() || is_conflicted(&index, path) {
            let below = match self.index(path) {
                Err(Stop::Refused(Refusal::Symlink)) => Vec::new(),
                below => vec![below?],
            };
            (UncommittedChange::Unstaged, below)
        } else {
            (UncommittedChange::Untracked, Vec::new())
        };
        let version = Version::Uncommitted(UncommittedVersion {
            text,
            change,
            below,
        });
        Ok((bytes, version))
    }

    /// A stash or a review snapshot, one change over its first parent.
    fn over_parent(
        &self,
        commit: Oid,
        path: &str,
        change: UncommittedChange,
    ) -> Result<Version, Stop> {
        let commit = self.repo.find_commit(commit)?;
        let text = self
            .tree_text(&commit.tree()?, path)?
            .ok_or_else(|| absent(path))?;
        let mut below = Vec::new();
        if commit.parent_count() > 0 {
            let diff = commit_diff(self.repo, &commit, &mut new_diff_options())?;
            below.extend(self.start_below(&diff, commit.parent_id(0)?, path)?);
        }
        Ok(Version::Uncommitted(UncommittedVersion {
            text,
            change,
            below,
        }))
    }

    /// The start at `commit` for `path`, followed back through the rename `diff`
    /// pairs, or `None` where the step added the file.
    fn start_below(
        &self,
        diff: &git2::Diff<'_>,
        commit: Oid,
        path: &str,
    ) -> Result<Option<Version>, Stop> {
        path_below(diff, path)?.map_or(Ok(None), |below| self.start(commit, &below))
    }

    /// Whether `core.symlinks` is off, so a link is checked out as a plain file
    /// holding its target.
    fn links_are_plain_files(&self) -> Result<bool, Stop> {
        match self.repo.config()?.get_bool("core.symlinks") {
            Ok(symlinks) => Ok(!symlinks),
            Err(error) if error.code() == ErrorCode::NotFound => Ok(false),
            Err(error) => Err(error.into()),
        }
    }
}

/// A submodule's or a link's entry mode, whose side has no lines.
fn refuse_special_mode(mode: u32) -> Result<(), Stop> {
    if mode == u32::from(FileMode::Commit) {
        return Err(Refusal::Submodule.into());
    }
    if mode == u32::from(FileMode::Link) {
        return Err(Refusal::Symlink.into());
    }
    Ok(())
}

/// Whether the index holds `path` only at the conflict stages 1 to 3.
fn is_conflicted(index: &git2::Index, path: &str) -> bool {
    (1..=3).any(|stage| index.get_path(Path::new(path), stage).is_some())
}

/// The path `path` had before `diff`'s step, or `None` where the step added it. A
/// path the step left alone has no delta and keeps its name.
fn path_below(diff: &git2::Diff<'_>, path: &str) -> Result<Option<String>, Stop> {
    let delta = diff
        .deltas()
        .filter(|delta| delta.status() != Delta::Deleted)
        .find(|delta| delta.new_file().path() == Some(Path::new(path)));
    match delta {
        None => Ok(Some(path.to_owned())),
        Some(delta) if matches!(delta.status(), Delta::Added | Delta::Untracked) => Ok(None),
        Some(delta) => delta
            .old_file()
            .path_bytes()
            .and_then(|old| std::str::from_utf8(old).ok())
            .map(|old| Some(old.to_owned()))
            .ok_or(Stop::Refused(Refusal::PathNotUtf8)),
    }
}

/// HEAD, then each commit a merge in progress brings in.
fn commits_under_index(repo: &Repository) -> Result<Vec<Oid>, TrunkError> {
    let mut commits: Vec<Oid> = head_commit(repo)?.into_iter().collect();
    for theirs in merge_heads(repo)? {
        if !commits.contains(&theirs) {
            commits.push(theirs);
        }
    }
    Ok(commits)
}

fn head_commit(repo: &Repository) -> Result<Option<Oid>, TrunkError> {
    match repo.head() {
        Ok(head) => Ok(Some(head.peel_to_commit()?.id())),
        Err(error) if matches!(error.code(), ErrorCode::UnbornBranch | ErrorCode::NotFound) => {
            Ok(None)
        }
        Err(error) => Err(error.into()),
    }
}

/// The commits a merge in progress brings in, one per line of `MERGE_HEAD`, which
/// libgit2 reads only through a mutable repository.
fn merge_heads(repo: &Repository) -> Result<Vec<Oid>, TrunkError> {
    let listed = match std::fs::read_to_string(repo.path().join("MERGE_HEAD")) {
        Ok(listed) => listed,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(TrunkError::new("io_error", error.to_string())),
    };
    listed
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| Oid::from_str(line).map_err(TrunkError::from))
        .collect()
}

fn absent(path: &str) -> Stop {
    Stop::Failed(TrunkError::new(
        "not_found",
        format!("no file at {path} on this side"),
    ))
}

/// Binary by the rule the diff views follow, decided once for every version in the
/// chain: a set `diff` attribute forces text, an unset one (`-diff`, `binary`) forces
/// binary, a named driver's `binary` setting decides, and otherwise libgit2's content
/// check on any version does.
fn is_binary_in_the_views(
    repo: &Repository,
    path: &str,
    version: &Version,
) -> Result<bool, TrunkError> {
    let attribute = repo.get_attr(Path::new(path), "diff", AttrCheckFlags::FILE_THEN_INDEX)?;
    Ok(match AttrValue::from_string(attribute) {
        AttrValue::False => true,
        AttrValue::True => false,
        AttrValue::String(driver) => {
            driver_binary(repo, driver)?.unwrap_or_else(|| any_version_has_a_nul(version))
        }
        AttrValue::Bytes(_) | AttrValue::Unspecified => any_version_has_a_nul(version),
    })
}

/// A named diff driver's `diff.<name>.binary`, which libgit2's driver lookup reads
/// before it falls back to checking content. Like libgit2's
/// `git_config__get_bool_force`, a value that is missing or not a boolean, `auto`
/// among them, leaves the content check to decide.
fn driver_binary(repo: &Repository, driver: &str) -> Result<Option<bool>, TrunkError> {
    Ok(repo
        .config()?
        .get_bool(&format!("diff.{driver}.binary"))
        .ok())
}

fn any_version_has_more_lines(version: &Version, lines: u32) -> bool {
    line_count(version.text()) > lines
        || matches!(version, Version::Uncommitted(uncommitted)
            if uncommitted.below.iter().any(|below| any_version_has_more_lines(below, lines)))
}

/// libgit2's content check on every version: a NUL in the first 8000 bytes, the
/// probe `git_diff_driver_content_is_binary` makes and [`is_binary`] ports.
fn any_version_has_a_nul(version: &Version) -> bool {
    is_binary(version.text())
        || matches!(version, Version::Uncommitted(uncommitted)
            if uncommitted.below.iter().any(any_version_has_a_nul))
}

#[cfg(test)]
mod tests {
    use std::fs;
    #[cfg(unix)]
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    use git2::build::CheckoutBuilder;
    use git2::{Oid, Repository, Signature, Time};

    use super::{ShownFile, commits_below, version_of};
    use crate::diff::{DiffRequestOptions, staged_view_diff, unstaged_view_diff};
    use crate::line_origin::{
        LineOrigin, LineOrigins, OriginOptions, Refusal, UncommittedChange, line_origins,
    };
    use crate::test_repo::{commit_files, fixture, head_commit, stage, stage_move};

    const EXACT: OriginOptions = OriginOptions {
        ignore_whitespace: false,
    };

    fn origins(repo: &Repository, shown: ShownFile, path: &str) -> Vec<LineOrigin> {
        let version = version_of(repo, shown, path).unwrap().unwrap();
        line_origins(&version, EXACT).unwrap().iter().collect()
    }

    fn refusal(repo: &Repository, shown: ShownFile, path: &str) -> Refusal {
        version_of(repo, shown, path).unwrap().unwrap_err()
    }

    fn held(commit: Oid, path: &str, line: u32) -> LineOrigin {
        LineOrigin::Held {
            commit,
            path: path.to_owned(),
            line,
        }
    }

    fn write(repo: &Repository, path: &str, contents: &[u8]) {
        fs::write(repo.workdir().unwrap().join(path), contents).unwrap();
    }

    fn signature() -> Signature<'static> {
        Signature::new("Fixture", "fixture@example.invalid", &Time::new(0, 0)).unwrap()
    }

    /// A commit on HEAD's parent line that no ref names, holding `files` over HEAD's tree.
    fn commit_beside_head(repo: &Repository, files: &[(&str, &str)]) -> Oid {
        let head = repo.find_commit(head_commit(repo)).unwrap();
        let mut tree = repo.treebuilder(Some(&head.tree().unwrap())).unwrap();
        for &(name, contents) in files {
            let blob = repo.blob(contents.as_bytes()).unwrap();
            tree.insert(name, blob, 0o100_644).unwrap();
        }
        let tree = repo.find_tree(tree.write().unwrap()).unwrap();
        repo.commit(None, &signature(), &signature(), "beside", &tree, &[&head])
            .unwrap()
    }

    mod commits_below {
        use super::*;

        fn below(repo: &Repository, shown: ShownFile, path: &str) -> Vec<(Oid, Vec<u8>)> {
            commits_below(repo, shown, path.as_bytes()).unwrap()
        }

        fn at(commit: Oid, path: &[u8]) -> (Oid, Vec<u8>) {
            (commit, path.to_vec())
        }

        #[cfg(unix)]
        #[test]
        fn names_head_at_the_path_that_is_not_utf8_a_staged_rename_left() {
            let (_dir, repo) = fixture();
            let head = staged_rename_from_latin1(&repo);

            assert_eq!(
                below(&repo, ShownFile::Index, "cafe.txt"),
                [at(head, b"caf\xe9.txt")]
            );
        }

        #[test]
        fn names_nothing_below_a_snapshot_with_no_parent() {
            let (_dir, repo) = fixture();
            commit_files(&repo, &[("f", Some("a\n"))]);
            let root = head_commit(&repo);

            assert_eq!(below(&repo, ShownFile::Snapshot(root), "f"), []);
        }

        #[test]
        fn names_a_commit_itself() {
            let (_dir, repo) = fixture();
            commit_files(&repo, &[("f", Some("a\n"))]);
            let head = head_commit(&repo);

            assert_eq!(below(&repo, ShownFile::Commit(head), "f"), [at(head, b"f")]);
        }

        #[test]
        fn names_head_at_the_path_of_a_file_removed_from_the_index() {
            let (_dir, repo) = fixture();
            commit_files(&repo, &[("f", Some("a\n"))]);
            let head = head_commit(&repo);
            let mut index = repo.index().unwrap();
            index.remove_path(Path::new("f")).unwrap();
            index.write().unwrap();

            assert_eq!(below(&repo, ShownFile::WorkingTree, "f"), [at(head, b"f")]);
        }

        #[test]
        fn names_head_at_the_path_a_staged_rename_left() {
            let (_dir, repo) = fixture();
            commit_files(&repo, &[("old.txt", Some("1\n2\n3\n4\n5\n"))]);
            let head = head_commit(&repo);
            stage_move(&repo, "old.txt", "new.txt");

            assert_eq!(
                below(&repo, ShownFile::WorkingTree, "new.txt"),
                [at(head, b"old.txt")]
            );
        }

        #[test]
        fn names_each_side_of_a_merge_at_its_own_path() {
            let (_dir, repo) = fixture();
            commit_files(&repo, &[("f", Some("1\n2\n3\n4\n5\n6\n"))]);
            let theirs = commit_beside_head(&repo, &[("f", "1\n2\n3\n4\nTHEIRS\n6\n")]);
            commit_files(&repo, &[("f", None), ("g", Some("1\n2\n3\n4\n5\n6\n"))]);
            let ours = head_commit(&repo);
            let theirs_commit = repo.find_annotated_commit(theirs).unwrap();
            repo.merge(
                &[&theirs_commit],
                None,
                Some(CheckoutBuilder::new().force()),
            )
            .unwrap();

            assert_eq!(
                below(&repo, ShownFile::Index, "g"),
                [at(ours, b"g"), at(theirs, b"f")]
            );
        }

        #[test]
        fn names_a_stashs_base_at_the_path_its_staged_rename_left() {
            let (_dir, mut repo) = fixture();
            commit_files(&repo, &[("old.txt", Some("1\n2\n3\n4\n5\n"))]);
            let base = head_commit(&repo);
            stage_move(&repo, "old.txt", "new.txt");
            let stash = repo.stash_save(&signature(), "wip", None).unwrap();

            assert_eq!(
                below(&repo, ShownFile::Stash(stash), "new.txt"),
                [at(base, b"old.txt")]
            );
        }

        #[test]
        fn names_nothing_below_a_working_tree_with_no_commit() {
            let (_dir, repo) = fixture();
            write(&repo, "f", b"a\n");

            assert_eq!(below(&repo, ShownFile::WorkingTree, "f"), []);
        }
    }

    const UNSTAGED: LineOrigin = LineOrigin::Written(UncommittedChange::Unstaged);
    const STAGED: LineOrigin = LineOrigin::Written(UncommittedChange::Staged);
    const UNTRACKED: LineOrigin = LineOrigin::Written(UncommittedChange::Untracked);

    #[test]
    fn holds_every_line_of_a_commit_on_that_commit() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("a\nb\n"))]);
        let head = head_commit(&repo);

        assert_eq!(
            origins(&repo, ShownFile::Commit(head), "f"),
            vec![held(head, "f", 1), held(head, "f", 2)]
        );
    }

    #[test]
    fn holds_every_line_of_head_on_heads_commit() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("a\nb\n"))]);
        let head = head_commit(&repo);

        assert_eq!(
            origins(&repo, ShownFile::Head, "f"),
            vec![held(head, "f", 1), held(head, "f", 2)]
        );
    }

    #[test]
    fn walks_the_working_tree_through_the_index_to_head() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("a\nb\n"))]);
        let head = head_commit(&repo);
        stage(&repo, &[("f", "a\nstaged\nb\n")]);
        write(&repo, "f", b"a\nstaged\nb\nunstaged\n");

        let found = origins(&repo, ShownFile::WorkingTree, "f");

        assert_eq!(
            found,
            vec![held(head, "f", 1), STAGED, held(head, "f", 2), UNSTAGED]
        );
    }

    #[test]
    fn writes_every_line_of_an_untracked_file_by_untracked() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("other", Some("x\n"))]);
        write(&repo, "f", b"a\nb\n");

        assert_eq!(
            origins(&repo, ShownFile::WorkingTree, "f"),
            vec![UNTRACKED, UNTRACKED]
        );
    }

    #[test]
    fn writes_every_line_of_a_file_removed_from_the_index_by_untracked() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("a\n"))]);
        let mut index = repo.index().unwrap();
        index.remove_path(Path::new("f")).unwrap();
        index.write().unwrap();

        assert_eq!(origins(&repo, ShownFile::WorkingTree, "f"), vec![UNTRACKED]);
    }

    #[test]
    fn writes_the_index_on_an_unborn_branch_by_staged() {
        let (_dir, repo) = fixture();
        stage(&repo, &[("f", "a\n")]);

        assert_eq!(origins(&repo, ShownFile::Index, "f"), vec![STAGED]);
    }

    #[test]
    fn holds_a_staged_move_on_heads_old_path() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("old.txt", Some("one\ntwo\nthree\nfour\n"))]);
        let head = head_commit(&repo);
        stage_move(&repo, "old.txt", "new.txt");

        let found = origins(&repo, ShownFile::Index, "new.txt");

        assert_eq!(
            found,
            (1..=4)
                .map(|line| held(head, "old.txt", line))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn reads_working_tree_line_endings_as_git_stores_them() {
        let (_dir, repo) = fixture();
        commit_files(
            &repo,
            &[(".gitattributes", Some("f text\n")), ("f", Some("a\nb\n"))],
        );
        let head = head_commit(&repo);
        write(&repo, "f", b"a\r\nb\r\n");

        assert_eq!(
            origins(&repo, ShownFile::WorkingTree, "f"),
            vec![held(head, "f", 1), held(head, "f", 2)]
        );
    }

    #[test]
    fn holds_a_merged_in_line_by_merge_head() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("1\n2\n3\n4\n5\n6\n"))]);
        let theirs = commit_beside_head(&repo, &[("f", "1\n2\n3\n4\nTHEIRS\n6\n")]);
        commit_files(&repo, &[("f", Some("1\nOURS\n3\n4\n5\n6\n"))]);
        let ours = head_commit(&repo);
        let theirs_commit = repo.find_annotated_commit(theirs).unwrap();
        repo.merge(
            &[&theirs_commit],
            None,
            Some(CheckoutBuilder::new().force()),
        )
        .unwrap();

        let found = origins(&repo, ShownFile::WorkingTree, "f");

        assert_eq!(
            found,
            vec![
                held(ours, "f", 1),
                held(ours, "f", 2),
                held(ours, "f", 3),
                held(ours, "f", 4),
                held(theirs, "f", 5),
                held(ours, "f", 6),
            ]
        );
    }

    #[test]
    fn walks_a_stash_over_its_base_as_one_change() {
        let (_dir, mut repo) = fixture();
        commit_files(&repo, &[("f", Some("a\nb\n"))]);
        let base = head_commit(&repo);
        stage(&repo, &[("f", "a\nstaged\nb\n")]);
        write(&repo, "f", b"a\nstaged\nb\nunstaged\n");
        let stash = repo.stash_save(&signature(), "wip", None).unwrap();

        let found = origins(&repo, ShownFile::Stash(stash), "f");

        let stashed = LineOrigin::Written(UncommittedChange::Stashed);
        assert_eq!(
            found,
            vec![
                held(base, "f", 1),
                stashed.clone(),
                held(base, "f", 2),
                stashed
            ]
        );
    }

    #[test]
    fn walks_a_review_snapshot_over_its_parent() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("a\n"))]);
        let parent = head_commit(&repo);
        let snapshot = commit_beside_head(&repo, &[("f", "a\nkept\n")]);

        let found = origins(&repo, ShownFile::Snapshot(snapshot), "f");

        assert_eq!(
            found,
            vec![
                held(parent, "f", 1),
                LineOrigin::Written(UncommittedChange::KeptByReview)
            ]
        );
    }

    #[test]
    fn refuses_a_file_libgit2_reads_as_binary() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("a\n"))]);
        write(&repo, "f", b"a\0b\n");

        assert_eq!(refusal(&repo, ShownFile::WorkingTree, "f"), Refusal::Binary);
    }

    #[test]
    fn refuses_a_text_file_the_attributes_mark_binary() {
        let (_dir, repo) = fixture();
        commit_files(
            &repo,
            &[(".gitattributes", Some("f binary\n")), ("f", Some("a\n"))],
        );
        write(&repo, "f", b"a\nb\n");

        assert_eq!(refusal(&repo, ShownFile::WorkingTree, "f"), Refusal::Binary);
    }

    #[test]
    fn reads_a_nul_file_as_text_where_the_diff_attribute_is_set() {
        let (_dir, repo) = fixture();
        commit_files(
            &repo,
            &[
                (".gitattributes", Some("f diff\n")),
                ("f", Some("a\0\nb\n")),
            ],
        );
        write(&repo, "f", b"a\0\nc\nb\n");
        let head = head_commit(&repo);

        assert_eq!(
            origins(&repo, ShownFile::WorkingTree, "f"),
            vec![
                held(head, "f", 1),
                LineOrigin::Written(UncommittedChange::Unstaged),
                held(head, "f", 2)
            ]
        );
    }

    #[test]
    fn checks_the_content_of_a_file_whose_diff_driver_leaves_binary_unset() {
        let (_dir, repo) = fixture();
        commit_files(
            &repo,
            &[(".gitattributes", Some("f diff=pdf\n")), ("f", Some("a\n"))],
        );
        write(&repo, "f", b"a\0b\n");

        assert_eq!(refusal(&repo, ShownFile::WorkingTree, "f"), Refusal::Binary);
    }

    #[test]
    fn refuses_a_text_file_whose_diff_driver_is_binary() {
        let (_dir, repo) = fixture();
        commit_files(
            &repo,
            &[(".gitattributes", Some("f diff=pdf\n")), ("f", Some("a\n"))],
        );
        repo.config()
            .unwrap()
            .set_bool("diff.pdf.binary", true)
            .unwrap();

        assert_eq!(refusal(&repo, ShownFile::WorkingTree, "f"), Refusal::Binary);
    }

    #[test]
    fn reads_a_nul_file_as_text_where_its_diff_driver_is_not_binary() {
        let (_dir, repo) = fixture();
        commit_files(
            &repo,
            &[
                (".gitattributes", Some("f diff=pdf\n")),
                ("f", Some("a\0\n")),
            ],
        );
        repo.config()
            .unwrap()
            .set_bool("diff.pdf.binary", false)
            .unwrap();
        let head = head_commit(&repo);

        assert_eq!(
            origins(&repo, ShownFile::WorkingTree, "f"),
            vec![held(head, "f", 1)]
        );
    }

    #[test]
    fn refuses_a_submodule() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("other", Some("x\n"))]);
        let head = repo.find_commit(head_commit(&repo)).unwrap();
        let mut tree = repo.treebuilder(Some(&head.tree().unwrap())).unwrap();
        tree.insert("module", head.id(), 0o160_000).unwrap();
        let tree = repo.find_tree(tree.write().unwrap()).unwrap();
        let commit = repo
            .commit(None, &signature(), &signature(), "gitlink", &tree, &[&head])
            .unwrap();

        assert_eq!(
            refusal(&repo, ShownFile::Commit(commit), "module"),
            Refusal::Submodule
        );
    }

    #[test]
    fn refuses_the_working_tree_of_a_conflicted_path() {
        let (_dir, repo) = fixture();
        crate::test_repo::conflict(&repo, "f", ["base\n", "ours\n", "theirs\n"]);

        assert_eq!(
            refusal(&repo, ShownFile::WorkingTree, "f"),
            Refusal::Conflicted
        );
    }

    #[test]
    fn refuses_the_index_of_a_conflicted_path() {
        let (_dir, repo) = fixture();
        crate::test_repo::conflict(&repo, "f", ["base\n", "ours\n", "theirs\n"]);

        assert_eq!(refusal(&repo, ShownFile::Index, "f"), Refusal::Conflicted);
    }

    fn link_tree(repo: &Repository, name: &str, target: &str) -> Oid {
        let head = repo.find_commit(head_commit(repo)).unwrap();
        let mut tree = repo.treebuilder(Some(&head.tree().unwrap())).unwrap();
        tree.insert(name, repo.blob(target.as_bytes()).unwrap(), 0o120_000)
            .unwrap();
        let tree = repo.find_tree(tree.write().unwrap()).unwrap();
        repo.commit(
            Some("HEAD"),
            &signature(),
            &signature(),
            "link",
            &tree,
            &[&head],
        )
        .unwrap()
    }

    fn index_entry(repo: &Repository, path: &[u8], id: Oid, mode: u32) {
        let mut index = repo.index().unwrap();
        index
            .add(&git2::IndexEntry {
                ctime: git2::IndexTime::new(0, 0),
                mtime: git2::IndexTime::new(0, 0),
                dev: 0,
                ino: 0,
                mode,
                uid: 0,
                gid: 0,
                file_size: 0,
                id,
                flags: 0,
                flags_extended: 0,
                path: path.to_vec(),
            })
            .unwrap();
        index.write().unwrap();
    }

    #[test]
    fn checks_the_content_where_a_diff_driver_reads_binary_as_auto() {
        let (_dir, repo) = fixture();
        commit_files(
            &repo,
            &[(".gitattributes", Some("f diff=pdf\n")), ("f", Some("a\n"))],
        );
        repo.config()
            .unwrap()
            .set_str("diff.pdf.binary", "auto")
            .unwrap();
        let head = head_commit(&repo);

        assert_eq!(
            origins(&repo, ShownFile::WorkingTree, "f"),
            vec![held(head, "f", 1)]
        );
    }

    #[test]
    #[cfg(unix)]
    fn refuses_a_staged_rename_from_a_path_that_is_not_utf8() {
        let (_dir, repo) = fixture();
        staged_rename_from_latin1(&repo);

        assert_eq!(
            refusal(&repo, ShownFile::Index, "cafe.txt"),
            Refusal::PathNotUtf8
        );
    }

    /// Commits `caf\xe9.txt`, a Latin-1 name, and stages its rename to `cafe.txt`,
    /// answering the commit.
    #[cfg(unix)]
    fn staged_rename_from_latin1(repo: &Repository) -> Oid {
        commit_files(repo, &[("other", Some("x\n"))]);
        let blob = repo.blob(b"a\nb\n").unwrap();
        index_entry(repo, b"caf\xe9.txt", blob, 0o100_644);
        let tree = repo
            .find_tree(repo.index().unwrap().write_tree().unwrap())
            .unwrap();
        let parent = repo.find_commit(head_commit(repo)).unwrap();
        let commit = repo
            .commit(
                Some("HEAD"),
                &signature(),
                &signature(),
                "latin-1",
                &tree,
                &[&parent],
            )
            .unwrap();
        let mut index = repo.index().unwrap();
        index
            .remove_path(Path::new(std::ffi::OsStr::from_bytes(b"caf\xe9.txt")))
            .unwrap();
        index.write().unwrap();
        index_entry(repo, b"cafe.txt", blob, 0o100_644);
        commit
    }

    #[test]
    fn holds_a_stashed_file_on_the_path_its_staged_rename_left() {
        let (_dir, mut repo) = fixture();
        commit_files(&repo, &[("old.txt", Some("1\n2\n3\n4\n5\n"))]);
        let base = head_commit(&repo);
        stage_move(&repo, "old.txt", "new.txt");
        write(&repo, "new.txt", b"1\n2\n3\n4\n5\n6\n");
        let stash = repo.stash_save(&signature(), "wip", None).unwrap();

        let found = origins(&repo, ShownFile::Stash(stash), "new.txt");

        let mut expected: Vec<LineOrigin> =
            (1..=5).map(|line| held(base, "old.txt", line)).collect();
        expected.push(LineOrigin::Written(UncommittedChange::Stashed));
        assert_eq!(found, expected);
    }

    #[test]
    fn writes_an_edit_to_a_skip_worktree_file_by_unstaged() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("a\nb\n"))]);
        let head = head_commit(&repo);
        let mut index = repo.index().unwrap();
        let mut entry = index.get_path(Path::new("f"), 0).unwrap();
        entry.flags_extended |= SKIP_WORKTREE;
        index.add(&entry).unwrap();
        index.write().unwrap();
        write(&repo, "f", b"a\nb\nc\n");

        assert_eq!(
            origins(&repo, ShownFile::WorkingTree, "f"),
            vec![held(head, "f", 1), held(head, "f", 2), UNSTAGED]
        );
    }

    /// The index entry flag `git update-index --skip-worktree` sets.
    const SKIP_WORKTREE: u16 = 1 << 14;

    #[test]
    fn writes_a_stat_clean_file_a_text_attribute_renormalizes_by_unstaged() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("a\r\nb\r\n"))]);
        write(&repo, ".gitattributes", b"f text\n");

        assert_eq!(
            origins(&repo, ShownFile::WorkingTree, "f"),
            vec![UNSTAGED, UNSTAGED]
        );
    }

    #[test]
    fn writes_a_file_that_replaces_a_staged_symlink_by_unstaged() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("target", Some("a\n"))]);
        let commit = link_tree(&repo, "f", "target");
        let mut index = repo.index().unwrap();
        index
            .read_tree(&repo.find_commit(commit).unwrap().tree().unwrap())
            .unwrap();
        index.write().unwrap();
        write(&repo, "f", b"a\n");

        assert_eq!(origins(&repo, ShownFile::WorkingTree, "f"), vec![UNSTAGED]);
    }

    #[test]
    fn writes_a_file_staged_as_a_rename_of_a_symlink_by_staged() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("other", Some("x\n"))]);
        let target = "a target path long enough to read as similar\n";
        let commit = link_tree(&repo, "link", target);
        let mut index = repo.index().unwrap();
        index
            .read_tree(&repo.find_commit(commit).unwrap().tree().unwrap())
            .unwrap();
        index.remove_path(Path::new("link")).unwrap();
        index.write().unwrap();
        index_entry(
            &repo,
            b"file",
            repo.blob(target.as_bytes()).unwrap(),
            0o100_644,
        );

        assert_eq!(origins(&repo, ShownFile::Index, "file"), vec![STAGED]);
    }

    #[test]
    fn refuses_the_working_tree_of_a_submodule() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("other", Some("x\n"))]);
        index_entry(&repo, b"module", head_commit(&repo), 0o160_000);
        fs::create_dir(dir.path().join("module")).unwrap();

        assert_eq!(
            refusal(&repo, ShownFile::WorkingTree, "module"),
            Refusal::Submodule
        );
    }

    #[test]
    fn refuses_the_index_of_a_submodule() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("other", Some("x\n"))]);
        index_entry(&repo, b"module", head_commit(&repo), 0o160_000);

        assert_eq!(
            refusal(&repo, ShownFile::Index, "module"),
            Refusal::Submodule
        );
    }

    #[test]
    fn refuses_a_symlink_in_a_commit() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("target", Some("a\n"))]);
        let commit = link_tree(&repo, "link", "target");

        assert_eq!(
            refusal(&repo, ShownFile::Commit(commit), "link"),
            Refusal::Symlink
        );
    }

    #[test]
    #[cfg(unix)]
    fn refuses_a_symlink_in_the_working_tree() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("target", Some("a\n"))]);
        std::os::unix::fs::symlink("target", dir.path().join("link")).unwrap();

        assert_eq!(
            refusal(&repo, ShownFile::WorkingTree, "link"),
            Refusal::Symlink
        );
    }

    #[test]
    fn refuses_a_symlink_checked_out_as_a_plain_file() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("target", Some("a\n"))]);
        link_tree(&repo, "link", "target");
        repo.config()
            .unwrap()
            .set_bool("core.symlinks", false)
            .unwrap();
        repo.checkout_head(Some(CheckoutBuilder::new().force()))
            .unwrap();

        assert_eq!(
            refusal(&repo, ShownFile::WorkingTree, "link"),
            Refusal::Symlink
        );
    }

    #[test]
    fn writes_a_file_that_replaced_a_symlink_by_its_own_change() {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("target", Some("a\n"))]);
        link_tree(&repo, "f", "target");
        fs::remove_file(dir.path().join("f")).ok();
        write(&repo, "f", b"a\n");
        stage(&repo, &[("f", "a\n")]);

        assert_eq!(origins(&repo, ShownFile::WorkingTree, "f"), vec![STAGED]);
    }

    #[test]
    fn holds_a_merged_in_line_by_merge_head_across_our_rename() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("1\n2\n3\n4\n5\n6\n"))]);
        let theirs = commit_beside_head(&repo, &[("f", "1\n2\n3\n4\nTHEIRS\n6\n")]);
        commit_files(&repo, &[("f", None), ("g", Some("1\n2\n3\n4\n5\n6\n"))]);
        let ours = head_commit(&repo);
        let theirs_commit = repo.find_annotated_commit(theirs).unwrap();
        repo.merge(
            &[&theirs_commit],
            None,
            Some(CheckoutBuilder::new().force()),
        )
        .unwrap();

        let found = origins(&repo, ShownFile::Index, "g");

        assert_eq!(
            found,
            vec![
                held(ours, "g", 1),
                held(ours, "g", 2),
                held(ours, "g", 3),
                held(ours, "g", 4),
                held(theirs, "f", 5),
                held(ours, "g", 6),
            ]
        );
    }

    #[test]
    fn holds_each_line_of_an_octopus_merge_by_the_head_that_brought_it() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("a\n"))]);
        let first = commit_beside_head(&repo, &[("f", "a\nb\n")]);
        let second = commit_beside_head(&repo, &[("f", "a\nc\n")]);
        let head = head_commit(&repo);
        stage(&repo, &[("f", "a\nb\nc\n")]);
        fs::write(
            repo.path().join("MERGE_HEAD"),
            format!("{first}\n{second}\n"),
        )
        .unwrap();

        assert_eq!(
            origins(&repo, ShownFile::Index, "f"),
            vec![
                held(head, "f", 1),
                held(first, "f", 2),
                held(second, "f", 2)
            ]
        );
    }

    #[test]
    fn reads_each_merge_head_once() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("a\n"))]);
        let theirs = commit_beside_head(&repo, &[("f", "a\nb\n")]);
        stage(&repo, &[("f", "a\nb\n")]);
        fs::write(
            repo.path().join("MERGE_HEAD"),
            format!("{theirs}\n{theirs}\n"),
        )
        .unwrap();

        let version = version_of(&repo, ShownFile::Index, "f").unwrap().unwrap();

        let crate::line_origin::Version::Uncommitted(staged) = version else {
            panic!("the index is an uncommitted version");
        };
        assert_eq!(staged.below.len(), 2);
    }

    #[test]
    fn refuses_a_text_file_whose_older_version_is_binary() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("a\0b\n"))]);
        write(&repo, "f", b"a\nb\n");

        assert_eq!(refusal(&repo, ShownFile::WorkingTree, "f"), Refusal::Binary);
    }

    #[test]
    fn writes_every_line_of_a_snapshot_with_no_parent_by_the_review() {
        let (_dir, repo) = fixture();
        let tree = {
            let mut builder = repo.treebuilder(None).unwrap();
            builder
                .insert("f", repo.blob(b"a\nb\n").unwrap(), 0o100_644)
                .unwrap();
            repo.find_tree(builder.write().unwrap()).unwrap()
        };
        let snapshot = repo
            .commit(None, &signature(), &signature(), "root", &tree, &[])
            .unwrap();

        let kept = LineOrigin::Written(UncommittedChange::KeptByReview);
        assert_eq!(
            origins(&repo, ShownFile::Snapshot(snapshot), "f"),
            vec![kept.clone(), kept]
        );
    }

    #[test]
    fn admits_a_version_exactly_at_the_size_cap() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("abc\n"))]);
        write(&repo, "f", b"abc\n");

        assert!(
            super::version_within(&repo, ShownFile::WorkingTree, "f", bytes(4))
                .unwrap()
                .is_ok()
        );
    }

    #[test]
    fn refuses_an_index_version_over_the_size_cap() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("ab\n"))]);
        stage(&repo, &[("f", "abcd\n")]);

        let refused = super::version_within(&repo, ShownFile::Index, "f", bytes(4)).unwrap();

        assert_eq!(refused, Err(Refusal::TooLarge));
    }

    fn bytes(bytes: u64) -> super::Limits {
        super::Limits {
            bytes,
            lines: crate::line_origin::MAX_LINES,
        }
    }

    fn lines(lines: u32) -> super::Limits {
        super::Limits {
            bytes: crate::line_origin::MAX_TEXT_BYTES,
            lines,
        }
    }

    #[test]
    fn refuses_a_version_below_the_shown_one_over_the_line_cap() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("a\nb\nc\n"))]);
        write(&repo, "f", b"a\nb\n");

        let refused = super::version_within(&repo, ShownFile::WorkingTree, "f", lines(2)).unwrap();

        assert_eq!(refused, Err(Refusal::TooLarge));
    }

    #[test]
    fn admits_a_version_exactly_at_the_line_cap() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("a\nb\n"))]);

        let admitted = super::version_within(&repo, ShownFile::WorkingTree, "f", lines(2)).unwrap();

        assert!(admitted.is_ok());
    }

    #[test]
    fn refuses_a_commit_version_over_the_size_cap() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("abcd\n"))]);

        let refused = super::version_within(&repo, ShownFile::Head, "f", bytes(4)).unwrap();

        assert_eq!(refused, Err(Refusal::TooLarge));
    }

    #[test]
    fn refuses_a_working_tree_file_over_the_size_cap() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("f", Some("ab\n"))]);
        write(&repo, "f", b"abcd\n");

        let refused = super::version_within(&repo, ShownFile::WorkingTree, "f", bytes(4)).unwrap();

        assert_eq!(refused, Err(Refusal::TooLarge));
    }

    /// A fixed-seed generator, so a failing case reproduces.
    struct Lcg(u64);

    impl Lcg {
        fn below(&mut self, bound: usize) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            usize::try_from(self.0 >> 33).unwrap() % bound
        }

        fn line(&mut self) -> &'static str {
            [
                "a\n", "b\n", "c\n", "  a\n", "a  \n", "\tb\n", "d\n", "}\n", "\n",
            ][self.below(9)]
        }

        fn text(&mut self) -> Vec<&'static str> {
            (0..self.below(12)).map(|_| self.line()).collect()
        }

        fn edit(&mut self, lines: &[&'static str]) -> Vec<&'static str> {
            let mut edited = lines.to_vec();
            for _ in 0..=self.below(3) {
                let at = self.below(edited.len() + 1);
                match self.below(3) {
                    0 => edited.insert(at, self.line()),
                    1 if at < edited.len() => {
                        edited.remove(at);
                    }
                    _ if at < edited.len() => edited[at] = self.line(),
                    _ => edited.push(self.line()),
                }
            }
            edited
        }
    }

    fn added_lines(diff: &git2::Diff<'_>, path: &str) -> Vec<u32> {
        let Some(delta) = diff
            .deltas()
            .position(|delta| delta.new_file().path() == Some(Path::new(path)))
        else {
            return Vec::new();
        };
        let Some(drawn) = git2::Patch::from_diff(diff, delta).unwrap() else {
            return Vec::new();
        };
        let mut added = Vec::new();
        for hunk in 0..drawn.num_hunks() {
            for line in 0..drawn.num_lines_in_hunk(hunk).unwrap() {
                let line = drawn.line_in_hunk(hunk, line).unwrap();
                if line.origin() == '+' {
                    added.push(line.new_lineno().unwrap());
                }
            }
        }
        added
    }

    fn written_lines(found: &LineOrigins, change: UncommittedChange) -> Vec<u32> {
        (1..)
            .zip(found.iter())
            .filter(|(_, origin)| *origin == LineOrigin::Written(change))
            .map(|(line, _)| line)
            .collect()
    }

    #[test]
    fn writes_exactly_the_lines_each_view_draws_as_added() {
        let (_dir, repo) = fixture();
        let mut random = Lcg(577);
        for case in 0..150 {
            let head = random.text();
            let staged = random.edit(&head);
            let working = random.edit(&staged);
            commit_files(&repo, &[("f", Some(&head.concat()))]);
            stage(&repo, &[("f", &staged.concat())]);
            write(&repo, "f", working.concat().as_bytes());

            for ignore_whitespace in [false, true] {
                let options = OriginOptions { ignore_whitespace };
                for context_lines in [0, 1, 3] {
                    let view = DiffRequestOptions {
                        context_lines,
                        ignore_whitespace,
                        show_full_file: false,
                    };
                    let shown = version_of(&repo, ShownFile::WorkingTree, "f")
                        .unwrap()
                        .unwrap();
                    let found = line_origins(&shown, options).unwrap();
                    let drawn = added_lines(&unstaged_view_diff(&repo, "f", &view).unwrap(), "f");
                    assert_eq!(
                        written_lines(&found, UncommittedChange::Unstaged),
                        drawn,
                        "unstaged, case {case}, {view:?}: {head:?} / {staged:?} / {working:?}"
                    );

                    let shown = version_of(&repo, ShownFile::Index, "f").unwrap().unwrap();
                    let found = line_origins(&shown, options).unwrap();
                    let drawn = added_lines(&staged_view_diff(&repo, &view).unwrap(), "f");
                    assert_eq!(
                        written_lines(&found, UncommittedChange::Staged),
                        drawn,
                        "staged, case {case}, {view:?}: {head:?} / {staged:?}"
                    );
                }
            }
        }
    }
}
