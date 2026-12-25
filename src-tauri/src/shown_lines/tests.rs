use super::*;
use tempfile::TempDir;
use trunk_git::test_repo::{commit_files, fixture};

fn two_lines() -> TempDir {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a.txt", Some("one\ntwo\n"))]);

    dir
}

fn lines(lines: RangeInclusive<u32>) -> ShownLines {
    ShownLines {
        shown: ShownFile::WorkingTree,
        path: "a.txt".to_owned(),
        lines,
        shown_id: None,
        origin: OriginOptions {
            ignore_whitespace: false,
        },
    }
}

fn blob_of(content: &[u8]) -> ObjectId {
    git2::Oid::hash_object(git2::ObjectType::Blob, content)
        .unwrap()
        .into()
}

fn refusal(shown: &ShownLines, dir: &TempDir) -> Code {
    shown.version(dir.path()).unwrap_err().code
}

#[test]
fn a_path_inside_gits_own_directory_is_refused() {
    let shown = ShownLines {
        path: ".git/config".to_owned(),
        ..lines(1..=1)
    };

    assert_eq!(refusal(&shown, &two_lines()), Code::InvalidPath);
}

#[test]
fn lines_from_zero_are_refused() {
    assert_eq!(refusal(&lines(0..=1), &two_lines()), Code::InvalidRange);
}

#[test]
fn lines_that_end_before_they_start_are_refused() {
    let backwards = RangeInclusive::new(3, 2);

    assert_eq!(refusal(&lines(backwards), &two_lines()), Code::InvalidRange);
}

#[test]
fn lines_past_the_end_of_the_file_are_refused_as_a_changed_version() {
    assert_eq!(refusal(&lines(2..=3), &two_lines()), Code::VersionChanged);
}

#[test]
fn a_file_other_than_the_one_the_view_drew_is_refused() {
    let shown = ShownLines {
        shown_id: Some(blob_of(b"one\n")),
        ..lines(1..=1)
    };

    assert_eq!(refusal(&shown, &two_lines()), Code::VersionChanged);
}

#[test]
fn the_file_the_view_drew_names_the_origin_of_each_line() {
    let shown = ShownLines {
        shown_id: Some(blob_of(b"one\ntwo\n")),
        ..lines(1..=2)
    };

    let origins = shown.origins(two_lines().path()).unwrap().unwrap();

    assert_eq!(origins.len(), 2);
}
