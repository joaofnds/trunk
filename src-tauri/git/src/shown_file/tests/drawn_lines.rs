mod found_lines;
mod generated_texts;

use crate::diff::{DiffRequestOptions, staged_diff, unstaged_view_diff};
use crate::line_origin::{OriginOptions, UncommittedChange, line_origins};
use crate::shown_file::{ShownFile, version_of};
use crate::test_repo::{commit_files, fixture, stage, write_file};
use found_lines::{added_lines, written_lines};
use generated_texts::GeneratedTexts;

#[test]
fn writes_exactly_the_lines_each_view_draws_as_added() {
    let (_dir, repo) = fixture();
    let mut generated = GeneratedTexts::from_seed(577);
    for case in 0..150 {
        let head = generated.text();
        let staged = generated.edited(&head);
        let working = generated.edited(&staged);
        commit_files(&repo, &[("f", Some(&head.concat()))]);
        stage(&repo, &[("f", &staged.concat())]);
        write_file(&repo, "f", working.concat().as_bytes());

        for ignore_whitespace in [false, true] {
            let options = OriginOptions { ignore_whitespace };
            for context_lines in [0, 1, 3] {
                let view = DiffRequestOptions {
                    context_lines,
                    ignore_whitespace,
                    show_full_file: false,
                };
                let shown = version_of(&repo, ShownFile::WorkingTree, &"f".into())
                    .unwrap()
                    .unwrap();
                let found = line_origins(&shown, options).unwrap();
                let drawn =
                    added_lines(&unstaged_view_diff(&repo, &"f".into(), &view).unwrap(), "f");
                assert_eq!(
                    written_lines(&found, UncommittedChange::Unstaged),
                    drawn,
                    "unstaged, case {case}, {view:?}: {head:?} / {staged:?} / {working:?}"
                );

                let shown = version_of(&repo, ShownFile::Index, &"f".into())
                    .unwrap()
                    .unwrap();
                let found = line_origins(&shown, options).unwrap();
                let drawn = added_lines(&staged_diff(&repo, &view).unwrap(), "f");
                assert_eq!(
                    written_lines(&found, UncommittedChange::Staged),
                    drawn,
                    "staged, case {case}, {view:?}: {head:?} / {staged:?}"
                );
            }
        }
    }
}
