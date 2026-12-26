use std::path::{Path, PathBuf};

use git2::Repository;
use tempfile::TempDir;
use trunk_git::test_repo::{commit_files, fixture};

use super::{Batch, Filter};
use crate::changes::{Changes, Paths};
use crate::git_dirs::{GitDirs, PathKind};

fn ignoring_target() -> (TempDir, Repository, PathBuf) {
    let (dir, repo) = fixture();
    commit_files(
        &repo,
        &[
            (".gitignore", Some("target/\n")),
            ("src.rs", Some("fn main() {}\n")),
        ],
    );
    let root = dir.path().canonicalize().unwrap();

    (dir, repo, root)
}

fn changed(root: &Path, relative: &[&str]) -> Changes {
    Changes::Paths(Paths::of(relative.iter().map(|path| root.join(path))).unwrap())
}

fn let_through(relative: &[&str]) -> Vec<(String, PathKind)> {
    let (_dir, repo, root) = ignoring_target();
    let mut filter = Filter::of(&root, GitDirs::of(&repo).unwrap());

    match filter.batch_of(changed(&root, relative)) {
        Some(Batch::Paths(paths)) => paths
            .into_iter()
            .map(|(path, kind)| (path.to_str().unwrap().to_owned(), kind))
            .collect(),
        Some(Batch::Unscoped) => panic!("a change that names its paths keeps them"),
        None => Vec::new(),
    }
}

macro_rules! filter_cases {
    ($($name:ident: $relative:expr => [$($path:literal is $kind:ident),*],)*) => {$(
        #[test]
        fn $name() {
            let expected: Vec<(String, PathKind)> =
                vec![$(($path.to_owned(), PathKind::$kind)),*];

            assert_eq!(let_through(&$relative), expected);
        }
    )*};
}

filter_cases! {
    an_edited_tracked_file_is_let_through: ["src.rs"] => ["src.rs" is Worktree],
    a_moved_branch_is_let_through: [".git/refs/heads/main"] => [".git/refs/heads/main" is Refs],
    a_moved_head_is_let_through: [".git/HEAD"] => [".git/HEAD" is GitState],
    each_path_keeps_its_own_kind: [".git/index", "src.rs"] => [".git/index" is Index, "src.rs" is Worktree],
    gits_bookkeeping_is_dropped: [".git/index.lock", ".git/objects/ab/cdef"] => [],
    build_output_git_ignores_is_dropped: ["target/debug/app"] => [],
    ignored_output_is_dropped_from_beside_the_index: [".git/index", "target/app"] => [".git/index" is Index],
}

#[test]
fn a_moved_head_is_let_through_where_the_worktree_ignores_its_git_directory() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let repo = Repository::init_opts(
        root.join("meta"),
        git2::RepositoryInitOptions::new()
            .no_dotgit_dir(true)
            .workdir_path(&root),
    )
    .unwrap();
    commit_files(&repo, &[(".gitignore", Some("meta/\n"))]);

    let batch =
        Filter::of(&root, GitDirs::of(&repo).unwrap()).batch_of(changed(&root, &["meta/HEAD"]));

    let head = ("meta/HEAD".into(), PathKind::GitState);
    assert_eq!(batch, Some(Batch::Paths(vec![head])));
}

#[test]
fn ignored_output_is_let_through_while_the_configuration_will_not_parse() {
    let (_dir, repo, root) = ignoring_target();
    let git = GitDirs::of(&repo).unwrap();
    std::fs::write(root.join(".git/config"), "[core\n").unwrap();

    let batch = Filter::of(&root, git).batch_of(changed(&root, &["target/app"]));

    let output = ("target/app".into(), PathKind::Worktree);
    assert_eq!(batch, Some(Batch::Paths(vec![output])));
}

#[test]
fn a_file_reported_through_the_resolved_root_is_named_in_the_worktree() {
    let (_dir, repo, root) = ignoring_target();
    let beside = TempDir::new().unwrap();
    let link = beside.path().join("link");
    std::os::unix::fs::symlink(&root, &link).unwrap();
    let mut filter = Filter::of(&link, GitDirs::of(&repo).unwrap());

    let batch = filter.batch_of(changed(&root, &["src.rs", "target/app"]));

    let source = ("src.rs".into(), PathKind::Worktree);
    assert_eq!(batch, Some(Batch::Paths(vec![source])));
}

#[test]
fn a_branch_moved_outside_a_linked_worktree_keeps_its_whole_path() {
    let (_dir, repo, main) = ignoring_target();
    let apart = TempDir::new().unwrap();
    let root = apart.path().canonicalize().unwrap().join("linked");
    repo.worktree("linked", &root, None).unwrap();
    let git = GitDirs::of(&Repository::open(&root).unwrap()).unwrap();
    let branch = main.join(".git/refs/heads/main");

    let batch = Filter::of(&root, git).batch_of(changed(&main, &[".git/refs/heads/main"]));

    assert_eq!(batch, Some(Batch::Paths(vec![(branch, PathKind::Refs)])));
}

#[test]
fn a_change_the_file_system_lost_track_of_is_let_through_unscoped() {
    let (_dir, repo, root) = ignoring_target();

    let batch = Filter::of(&root, GitDirs::of(&repo).unwrap()).batch_of(Changes::Unscoped);

    assert_eq!(batch, Some(Batch::Unscoped));
}

mod is_only {
    use super::{Batch, PathKind};

    fn batch(kinds: &[PathKind]) -> Batch {
        Batch::Paths(kinds.iter().map(|&kind| ("path".into(), kind)).collect())
    }

    #[test]
    fn holds_for_a_batch_whose_every_path_is_of_the_kind() {
        assert!(batch(&[PathKind::Refs, PathKind::Refs]).is_only(PathKind::Refs));
    }

    #[test]
    fn fails_for_a_batch_with_a_path_of_another_kind() {
        assert!(!batch(&[PathKind::Refs, PathKind::Index]).is_only(PathKind::Refs));
    }

    #[test]
    fn fails_for_an_unscoped_batch() {
        assert!(!Batch::Unscoped.is_only(PathKind::Refs));
    }
}
