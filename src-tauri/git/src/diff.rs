//! How every diff Trunk shows, counts or stages against is built: the base options, the
//! view's options layered on them, the rename pairing, and the commit, staged and
//! unstaged diffs built from them.

use serde::Deserialize;
use std::sync::Arc;

use crate::error::TrunkError;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffRequestOptions {
    #[serde(default = "default_context_lines")]
    pub context_lines: u32,
    #[serde(default)]
    pub ignore_whitespace: bool,
    #[serde(default)]
    pub show_full_file: bool,
}

const fn default_context_lines() -> u32 {
    3
}

impl Default for DiffRequestOptions {
    fn default() -> Self {
        Self {
            context_lines: 3,
            ignore_whitespace: false,
            show_full_file: false,
        }
    }
}

/// Whether HEAD names a branch with no commit yet.
#[must_use]
pub fn is_head_unborn(repo: &git2::Repository) -> bool {
    match repo.head() {
        Err(e) => e.code() == git2::ErrorCode::UnbornBranch,
        Ok(_) => false,
    }
}

/// HEAD's tree, or none on a branch with no commit yet.
///
/// # Errors
///
/// Returns the git error when HEAD will not read or its commit holds no tree.
pub fn head_tree(repo: &git2::Repository) -> Result<Option<git2::Tree<'_>>, TrunkError> {
    match repo.head() {
        Ok(head) => Ok(Some(head.peel_to_tree()?)),
        Err(error) if error.code() == git2::ErrorCode::UnbornBranch => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Every diff Trunk computes starts here.
///
/// The indent heuristic matches git CLI's default hunk boundaries; staging
/// builds from the same base, and receives the same `DiffRequestOptions` the
/// view was rendered with, so it finds the hunk the view showed (TRUNK-73).
#[must_use]
pub fn new_diff_options() -> git2::DiffOptions {
    let mut opts = git2::DiffOptions::new();
    opts.indent_heuristic(true);
    opts
}

/// Diff options for one file's workdir diff, untracked content included.
///
/// Display (`diff_unstaged_inner`) and staging both build from here, and both
/// layer the request's options on top; the two must see the same deltas *and*
/// the same hunk boundaries for staging to find the hunk the view showed.
#[must_use]
pub fn workdir_diff_opts(file_path: impl AsRef<[u8]>) -> git2::DiffOptions {
    let mut opts = new_diff_options();
    opts.pathspec(file_path.as_ref());
    opts.disable_pathspec_match(true);
    opts.include_untracked(true);
    opts.recurse_untracked_dirs(true);
    opts.show_untracked_content(true);
    opts
}

/// Pair a diff's add/delete deltas into renames, in place.
///
/// Every diff Trunk shows, counts, or stages against runs through here with the
/// same options, so one file cannot read as a rename in the view and as an
/// add-plus-delete in staging. libgit2's
/// defaults match git CLI's (50% similarity, renames only), which is what the
/// reference renderings in doc-44 show; copy detection stays off, as in git.
///
/// # Errors
///
/// Returns the git error when libgit2 cannot compare the deltas' contents.
pub fn detect_renames(diff: &mut git2::Diff) -> Result<(), TrunkError> {
    let mut find_opts = git2::DiffFindOptions::new();
    find_opts.renames(true);

    diff.find_similar(Some(&mut find_opts))?;
    Ok(())
}

/// A commit's diff against its first parent, or against the empty tree when it
/// is a root. Renames are already paired, so callers see the same deltas
/// whether they walk the lines or only read `stats()`.
///
/// # Errors
///
/// Returns the git error when the commit's or its parent's tree will not read, or the
/// diff will not build.
pub fn commit_diff<'r>(
    repo: &'r git2::Repository,
    commit: &git2::Commit<'r>,
    opts: &mut git2::DiffOptions,
) -> Result<git2::Diff<'r>, TrunkError> {
    let commit_tree = commit.tree()?;

    let mut diff = if commit.parent_count() == 0 {
        repo.diff_tree_to_tree(None, Some(&commit_tree), Some(opts))?
    } else {
        let parent_tree = commit.parent(0)?.tree()?;
        repo.diff_tree_to_tree(Some(&parent_tree), Some(&commit_tree), Some(opts))?
    };
    detect_renames(&mut diff)?;

    Ok(diff)
}

/// The index's diff against HEAD, or against the empty tree on an unborn
/// branch. Renames are already paired, as in `commit_diff`.
///
/// # Errors
///
/// Returns the git error when HEAD, its tree or the index will not read, or the diff
/// will not build.
pub fn staged_diff<'r>(
    repo: &'r git2::Repository,
    opts: &mut git2::DiffOptions,
) -> Result<git2::Diff<'r>, TrunkError> {
    let mut diff = repo.diff_tree_to_index(head_tree(repo)?.as_ref(), None, Some(opts))?;
    detect_renames(&mut diff)?;

    Ok(diff)
}

/// Layer a request's view options onto a diff's base options.
///
/// Both `context_lines` and `ignore_whitespace` move hunk *boundaries*, not
/// just their line spans: ignoring whitespace drops whitespace-only hunks
/// entirely, and a wide context merges neighbouring hunks into one. A staging
/// gesture finds the hunk the user saw by its lines, so it only finds it in a
/// diff built with the same options, which is why every staging path takes the
/// view's options and comes through here rather than diffing with the defaults
/// (TRUNK-73).
pub fn apply_request_options(opts: &mut git2::DiffOptions, req: &DiffRequestOptions) {
    let context = if req.show_full_file {
        100_000 // practical cap for full-file view
    } else {
        req.context_lines
    };
    opts.context_lines(context);
    opts.ignore_whitespace(req.ignore_whitespace);
}

/// One file's unstaged diff, index → workdir, under the view's options: the diff
/// the view shows and the one a staging gesture looks for the shown hunk in.
///
/// # Errors
///
/// Returns the git error when the index or the working tree will not read.
pub fn unstaged_view_diff<'r>(
    repo: &'r git2::Repository,
    file_path: impl AsRef<[u8]>,
    options: &DiffRequestOptions,
) -> Result<git2::Diff<'r>, TrunkError> {
    if file_path.as_ref().contains(&0) {
        return Err(TrunkError::new(
            "invalid_path",
            "Git paths cannot contain NUL",
        ));
    }

    let mut opts = workdir_diff_opts(file_path);
    apply_request_options(&mut opts, options);
    Ok(repo.diff_index_to_workdir(None, Some(&mut opts))?)
}

/// The staged diff, HEAD → index, under the view's options: the diff the view
/// shows and the one a staging gesture looks for the shown hunk in.
///
/// It is deliberately not narrowed by a pathspec: that would strip a rename's
/// old side before `find_similar` could pair it, leaving a caller acting on a
/// whole-file add where the user saw a one-line edit. Callers pick their delta
/// out of the whole diff instead.
///
/// # Errors
///
/// Returns whatever `staged_diff` returns.
pub fn staged_view_diff<'r>(
    repo: &'r git2::Repository,
    options: &DiffRequestOptions,
) -> Result<git2::Diff<'r>, TrunkError> {
    let mut opts = new_diff_options();
    apply_request_options(&mut opts, options);
    staged_diff(repo, &mut opts)
}

/// Which side of a hunk a line is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Context,
    Add,
    Delete,
    /// Git's note that a side ends without a newline.
    NoNewline,
}

/// One line of a hunk as git holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub origin: Origin,
    /// The bytes git holds for the line, its newline included, which need not be UTF-8.
    pub content: Vec<u8>,
    pub old_lineno: Option<u32>,
    pub new_lineno: Option<u32>,
}

/// The path and mode a patch can create, move or remove.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchFile {
    pub path: Vec<u8>,
    pub mode: u32,
}

impl PatchFile {
    fn of(file: &git2::DiffFile<'_>) -> Option<Arc<Self>> {
        if !file.exists() {
            return None;
        }

        Some(Arc::new(Self {
            path: file.path_bytes()?.to_vec(),
            mode: file.mode().into(),
        }))
    }
}

/// One hunk of a file's patch, with its lines in libgit2's patch order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    /// A patch can move a file. The same lines under a new name are a different action.
    pub old_file: Option<Arc<PatchFile>>,
    pub new_file: Option<Arc<PatchFile>>,
    /// The `@@ -a,b +c,d @@` line as git writes it, with its newline.
    pub header: Vec<u8>,
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
    pub lines: Vec<Line>,
}

impl Line {
    /// The line libgit2 reports.
    ///
    /// EOFNL markers ('<', '>', '=') carry line numbers too (probed, git2 0.21),
    /// which name no line of either file, so they carry none here. They keep their
    /// seat in the hunk because staging addresses lines by their index in it, which
    /// is libgit2's own patch line index.
    #[must_use]
    pub fn of(line: &git2::DiffLine<'_>) -> Self {
        let raw_origin = line.origin();
        let origin = match raw_origin {
            '+' => Origin::Add,
            '-' => Origin::Delete,
            '<' | '>' | '=' => Origin::NoNewline,
            _ => Origin::Context,
        };
        let (old_lineno, new_lineno) = if matches!(raw_origin, '+' | '-' | ' ') {
            (line.old_lineno(), line.new_lineno())
        } else {
            (None, None)
        };

        Self {
            origin,
            content: line.content().to_vec(),
            old_lineno,
            new_lineno,
        }
    }
}

impl Hunk {
    /// Whether this is the hunk a view showed as `shown`: the same lines, starting on the
    /// same line of the old side.
    ///
    /// The old side is the one an edit elsewhere usually leaves in place, since the
    /// working tree changes under an unstaged diff and the index under a staged one. An
    /// edit to the old side above the hunk moves its start, and the hunk then reads as
    /// another rather than a guess.
    #[must_use]
    pub fn is_shown_as(&self, shown: &Self) -> bool {
        self.old_start == shown.old_start
            && self.old_file == shown.old_file
            && self.new_file == shown.new_file
            && self.lines.len() == shown.lines.len()
            && self
                .lines
                .iter()
                .zip(&shown.lines)
                .all(|(line, shown)| line.origin == shown.origin && line.content == shown.content)
    }

    /// The index of every added or deleted line, which is the whole hunk to act on.
    #[must_use]
    pub fn changed_lines(&self) -> Vec<u32> {
        (0..)
            .zip(&self.lines)
            .filter(|(_, line)| matches!(line.origin, Origin::Add | Origin::Delete))
            .map(|(index, _)| index)
            .collect()
    }
}

/// Every hunk of one patch, with its lines.
///
/// # Errors
///
/// Returns the git error when a hunk or a line will not read.
pub fn hunks_of(patch: &git2::Patch<'_>) -> Result<Vec<Hunk>, TrunkError> {
    let delta = patch.delta();
    let old_file = PatchFile::of(&delta.old_file());
    let new_file = PatchFile::of(&delta.new_file());
    let mut hunks = Vec::with_capacity(patch.num_hunks());

    for hunk_index in 0..patch.num_hunks() {
        let (hunk, line_count) = patch.hunk(hunk_index)?;
        let mut read = Hunk {
            old_file: old_file.clone(),
            new_file: new_file.clone(),
            header: hunk.header().to_vec(),
            old_start: hunk.old_start(),
            old_lines: hunk.old_lines(),
            new_start: hunk.new_start(),
            new_lines: hunk.new_lines(),
            lines: Vec::with_capacity(line_count),
        };
        for line_index in 0..line_count {
            read.lines
                .push(Line::of(&patch.line_in_hunk(hunk_index, line_index)?));
        }
        hunks.push(read);
    }

    Ok(hunks)
}

/// Where `diff` holds the file at `file_path`: the delta naming it on its new side or,
/// failing that, on its old side, so a renamed file is found by either of its paths.
/// None when `diff` did not change it.
#[must_use]
pub fn file_index(diff: &git2::Diff<'_>, file_path: &[u8]) -> Option<usize> {
    diff.deltas()
        .position(|delta| delta.new_file().path_bytes() == Some(file_path))
        .or_else(|| {
            diff.deltas()
                .position(|delta| delta.old_file().path_bytes() == Some(file_path))
        })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use git2::{Oid, Repository, Signature};
    use tempfile::TempDir;

    use super::{Hunk, Line, Origin, file_index, hunks_of, new_diff_options};

    fn fixture() -> (TempDir, Repository) {
        let dir = TempDir::new().unwrap();
        let repo = Repository::init(dir.path()).unwrap();

        (dir, repo)
    }

    fn commit(repo: &Repository, files: &[(&str, &[u8])]) -> Oid {
        let mut index = repo.index().unwrap();
        index.clear().unwrap();
        for (name, contents) in files {
            std::fs::write(repo.workdir().unwrap().join(name), contents).unwrap();
            index.add_path(Path::new(name)).unwrap();
        }
        index.write().unwrap();
        let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
        let signature =
            Signature::new("Fixture", "fixture@example.invalid", &git2::Time::new(0, 0)).unwrap();
        let parent = repo.head().ok().and_then(|head| head.peel_to_commit().ok());
        let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();

        repo.commit(
            Some("HEAD"),
            &signature,
            &signature,
            "change",
            &tree,
            &parents,
        )
        .unwrap()
    }

    /// The hunks of the one file the commit at HEAD changed.
    fn hunks_of_head(repo: &Repository) -> Vec<Hunk> {
        let commit = repo.head().unwrap().peel_to_commit().unwrap();
        let diff = super::commit_diff(repo, &commit, &mut new_diff_options()).unwrap();
        let patch = git2::Patch::from_diff(&diff, 0).unwrap().unwrap();

        hunks_of(&patch).unwrap()
    }

    fn head_diff(repo: &Repository) -> git2::Diff<'_> {
        let commit = repo.head().unwrap().peel_to_commit().unwrap();

        super::commit_diff(repo, &commit, &mut new_diff_options()).unwrap()
    }

    #[test]
    fn a_line_keeps_the_bytes_git_holds_for_it() {
        let (_dir, repo) = fixture();
        commit(&repo, &[("a.txt", b"caf\xe9\n")]);

        let hunks = hunks_of_head(&repo);

        assert_eq!(hunks[0].lines[0].content, b"caf\xe9\n");
    }

    #[test]
    fn each_line_carries_its_origin_and_the_lines_it_is_on() {
        let (_dir, repo) = fixture();
        commit(&repo, &[("a.txt", b"kept\ngone\n")]);
        commit(&repo, &[("a.txt", b"kept\ncome\n")]);

        let hunks = hunks_of_head(&repo);

        assert_eq!(
            hunks[0].lines,
            [
                Line {
                    origin: Origin::Context,
                    content: b"kept\n".to_vec(),
                    old_lineno: Some(1),
                    new_lineno: Some(1)
                },
                Line {
                    origin: Origin::Delete,
                    content: b"gone\n".to_vec(),
                    old_lineno: Some(2),
                    new_lineno: None
                },
                Line {
                    origin: Origin::Add,
                    content: b"come\n".to_vec(),
                    old_lineno: None,
                    new_lineno: Some(2)
                },
            ]
        );
    }

    #[test]
    fn a_note_that_a_side_ends_without_a_newline_is_on_no_line() {
        let (_dir, repo) = fixture();
        commit(&repo, &[("a.txt", b"open")]);

        let hunks = hunks_of_head(&repo);

        assert_eq!(
            hunks[0].lines[1],
            Line {
                origin: Origin::NoNewline,
                content: b"\n\\ No newline at end of file\n".to_vec(),
                old_lineno: None,
                new_lineno: None
            }
        );
    }

    #[test]
    fn a_hunk_carries_its_header_and_the_lines_it_spans() {
        let (_dir, repo) = fixture();
        commit(&repo, &[("a.txt", b"one\ntwo\n")]);
        commit(&repo, &[("a.txt", b"one\n2\nthree\n")]);

        let hunk = &hunks_of_head(&repo)[0];

        assert_eq!(
            (
                hunk.header.as_slice(),
                hunk.old_start,
                hunk.old_lines,
                hunk.new_start,
                hunk.new_lines
            ),
            (b"@@ -1,2 +1,3 @@\n".as_slice(), 1, 2, 1, 3)
        );
    }

    mod file_index {
        use super::*;

        #[test]
        fn finds_a_file_by_its_path() {
            let (_dir, repo) = fixture();
            commit(&repo, &[("a.txt", b"a\n"), ("b.txt", b"b\n")]);

            assert_eq!(file_index(&head_diff(&repo), b"b.txt"), Some(1));
        }

        #[test]
        fn finds_a_renamed_file_by_the_path_it_had() {
            let (_dir, repo) = fixture();
            commit(&repo, &[("old.txt", b"one\ntwo\nthree\n")]);
            commit(&repo, &[("new.txt", b"one\ntwo\nthree\n")]);

            assert_eq!(file_index(&head_diff(&repo), b"old.txt"), Some(0));
        }

        #[test]
        fn finds_nothing_for_a_file_the_diff_left_alone() {
            let (_dir, repo) = fixture();
            commit(&repo, &[("a.txt", b"a\n")]);

            assert_eq!(file_index(&head_diff(&repo), b"b.txt"), None);
        }
    }

    mod head_tree {
        use super::*;
        use crate::diff::head_tree;

        #[test]
        fn is_the_tree_of_the_commit_head_names() {
            let (_dir, repo) = fixture();
            let oid = commit(&repo, &[("a.txt", b"a\n")]);

            let tree = head_tree(&repo).unwrap();

            assert_eq!(
                tree.map(|tree| tree.id()),
                Some(repo.find_commit(oid).unwrap().tree_id())
            );
        }

        #[test]
        fn is_none_on_a_branch_with_no_commit() {
            let (_dir, repo) = fixture();

            let tree = head_tree(&repo).unwrap();

            assert!(tree.is_none());
        }

        #[test]
        fn fails_when_head_will_not_read() {
            let (dir, repo) = fixture();
            std::fs::write(dir.path().join(".git/HEAD"), "ref: refs/heads/a..b\n").unwrap();

            let tree = head_tree(&repo);

            assert!(tree.is_err());
        }
    }

    /// A shown hunk rewriting "old" as "new" under one line of context, from `old_start`.
    fn rewrite_at(old_start: u32) -> Hunk {
        let line = |origin, content: &[u8]| Line {
            origin,
            content: content.to_vec(),
            old_lineno: None,
            new_lineno: None,
        };

        Hunk {
            old_file: None,
            new_file: None,
            header: format!("@@ -{old_start},2 +{old_start},2 @@\n").into_bytes(),
            old_start,
            old_lines: 2,
            new_start: old_start,
            new_lines: 2,
            lines: vec![
                line(Origin::Context, b"before\n"),
                line(Origin::Delete, b"old\n"),
                line(Origin::Add, b"new\n"),
            ],
        }
    }

    mod is_shown_as {
        use super::*;

        #[test]
        fn holds_for_the_same_lines_from_the_same_old_line() {
            assert!(rewrite_at(20).is_shown_as(&rewrite_at(20)));
        }

        #[test]
        fn holds_for_a_hunk_whose_new_side_moved() {
            let mut moved = rewrite_at(20);
            moved.new_start = 21;
            moved.header = b"@@ -20,2 +21,2 @@\n".to_vec();

            assert!(moved.is_shown_as(&rewrite_at(20)));
        }

        #[test]
        fn fails_for_the_same_lines_from_another_old_line() {
            assert!(!rewrite_at(21).is_shown_as(&rewrite_at(20)));
        }

        #[test]
        fn fails_for_a_hunk_holding_more_lines_than_shown() {
            let mut fewer = rewrite_at(20);
            fewer.lines.pop();

            assert!(!rewrite_at(20).is_shown_as(&fewer));
        }

        #[test]
        fn fails_for_a_line_whose_origin_changed() {
            let mut flipped = rewrite_at(20);
            flipped.lines[1].origin = Origin::Context;

            assert!(!flipped.is_shown_as(&rewrite_at(20)));
        }

        #[test]
        fn fails_for_a_line_whose_bytes_changed() {
            let mut rewritten = rewrite_at(20);
            rewritten.lines[2].content = b"new\xff\n".to_vec();

            assert!(!rewritten.is_shown_as(&rewrite_at(20)));
        }
    }

    mod changed_lines {
        use super::*;

        #[test]
        fn names_each_added_and_deleted_line_by_its_place_in_the_hunk() {
            let (_dir, repo) = fixture();
            commit(&repo, &[("a.txt", b"one\ntwo")]);
            commit(&repo, &[("a.txt", b"one\nTWO")]);

            let hunk = &hunks_of_head(&repo)[0];

            assert_eq!(hunk.changed_lines(), [1, 3]);
        }
    }
}
