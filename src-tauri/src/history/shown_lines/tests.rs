mod shown;

use super::*;
use shown::{blob_of, lines, refusal, two_lines};

#[test]
fn a_path_inside_gits_own_directory_is_refused() {
    let shown = ShownLines {
        path: ".git/config".into(),
        ..lines(1..=1)
    };

    assert_eq!(refusal(&shown, &two_lines()), Code::InvalidPath);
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
