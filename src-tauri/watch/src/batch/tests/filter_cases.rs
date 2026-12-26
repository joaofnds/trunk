use trunk_git::test_repo::ignoring_target;

use crate::batch::{Batch, Filter};
use crate::git_dirs::{GitDirs, PathKind};
use crate::test_changes::changed;

pub(super) fn let_through(relative: &[&str]) -> Vec<(String, PathKind)> {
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

pub(super) use filter_cases;
