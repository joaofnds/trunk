use tempfile::TempDir;
use trunk_git::error::Code;

use crate::file_diff::current_file::cache::CurrentSourceCache;

pub(super) fn assert_refused(file_path: &str) {
    let dir = TempDir::new().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();

    let error = CurrentSourceCache::default()
        .current_file_diff(&repo, &file_path.into())
        .unwrap_err();

    assert_eq!(
        error.code,
        Code::InvalidPath,
        "{file_path} should be refused"
    );
}

macro_rules! refuses_path {
    ($($name:ident => $file_path:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert_refused($file_path);
            }
        )*
    };
}

pub(super) use refuses_path;
