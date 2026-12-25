use tempfile::TempDir;
use trunk_git::test_repo::fixture;

use super::session::Session;
use crate::fixture::commit_files;

pub(super) fn two_files_changed() -> TempDir {
    let (dir, repo) = fixture();
    let lines: Vec<String> = (1..=30).map(|n| format!("line {n}\n")).collect();
    commit_files(
        &repo,
        &[("a.txt", Some(&lines.concat())), ("b.txt", Some("beta\n"))],
        "first",
    );
    let mut edited = lines;
    edited[1] = "LINE TWO\n".to_owned();
    edited[19] = "LINE TWENTY\n".to_owned();
    commit_files(
        &repo,
        &[
            ("a.txt", Some(&edited.concat())),
            ("b.txt", Some("beta\ngamma\n")),
        ],
        "second: edit both files",
    );

    dir
}

pub(super) fn session() -> Session {
    Session::open(two_files_changed(), 150, 30)
}

pub(super) fn lines_with(edits: &[(usize, &str)]) -> String {
    let mut lines: Vec<String> = (1..=30).map(|n| format!("line {n}\n")).collect();
    lines[1] = "LINE TWO\n".to_owned();
    lines[19] = "LINE TWENTY\n".to_owned();
    for &(number, text) in edits {
        lines[number - 1] = format!("{text}\n");
    }

    lines.concat()
}
