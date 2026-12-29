use trunk_git::error::Code;
use trunk_git::status::Change;
use trunk_git::test_repo::mark_intent_to_add;

use crate::common::context::TestContext;
use crate::diff::fixtures::commits::one_commit;
use crate::diff::fixtures::drawn::drawn;
use crate::diff::fixtures::edits::uncommitted_edit;

#[test]
fn an_edited_file_shows_the_line_it_had_and_the_line_it_has() {
    let context = uncommitted_edit("a.txt", "one\n", "two\n");

    let file = context.diff_unstaged("a.txt").unwrap();

    assert_eq!(drawn(&file), "-one\n+two\n");
}

#[test]
fn a_file_without_an_edit_has_no_diff() {
    let context = one_commit();

    assert!(!context.has_unstaged_diff("README.md"));
}

#[test]
fn a_path_with_a_nul_is_refused() {
    let context = TestContext::new_empty();

    let result = context.diff_unstaged("prefix\0suffix");

    assert_eq!(result.unwrap_err().code, Code::InvalidPath);
}

#[test]
fn a_file_replaced_by_a_folder_shows_its_own_removal() {
    let context = TestContext::builder()
        .with_file("config", "one\n")
        .with_commit("Initial commit")
        .build();
    std::fs::remove_file(context.repo_path().join("config")).unwrap();
    context.write("config/a", "a\n");

    let file = context.diff_unstaged("config").unwrap();

    assert_eq!(
        (file.path.text.as_str(), file.status),
        ("config", Some(Change::Deleted))
    );
}

mod a_new_file {
    use super::*;

    #[test]
    fn shows_every_line_as_added() {
        let context = one_commit();
        context.write("new.txt", "one\ntwo\n");

        let file = context.diff_unstaged("new.txt").unwrap();

        assert_eq!(drawn(&file), "+one\n+two\n");
    }

    #[test]
    fn shows_its_lines_in_a_new_folder_too() {
        let context = one_commit();
        context.write("docs/new.txt", "one\ntwo\n");

        let file = context.diff_unstaged("docs/new.txt").unwrap();

        assert_eq!(file.path.text, "docs/new.txt");
        assert_eq!(drawn(&file), "+one\n+two\n");
    }

    #[test]
    fn is_untracked_until_it_is_staged() {
        let context = one_commit();
        context.write("new.txt", "one\n");

        let untracked = context.diff_unstaged("new.txt").unwrap();
        context.stage_file("new.txt").unwrap();
        let staged = context.diff_staged("new.txt").unwrap();

        assert_eq!(
            (untracked.status, untracked.untracked),
            (Some(Change::New), true)
        );
        assert_eq!(
            (staged.status, staged.untracked),
            (Some(Change::New), false)
        );
    }

    #[test]
    fn stays_new_when_marked_to_be_added() {
        let context = one_commit();
        context.write("new.txt", "one\n");
        mark_intent_to_add(&context.repo(), "new.txt");

        let file = context.diff_unstaged("new.txt").unwrap();

        assert_eq!(file.status, Some(Change::New));
    }
}
