use std::fs;

use super::super::discard_paths;
use super::fixtures::{committed, discard_the_whole_list, edited};
use crate::error::Code;
use crate::test_repo::{OpenEditor, code};

#[test]
fn discarding_an_edit_keeps_it_and_the_editors_next_save() {
    let repository = edited("draft", "committed\n", "edited\n");
    let editor = OpenEditor::on(&repository.repo_path().join("draft"));

    let discarded = code(discard_paths(&repository.repo(), &["draft".into()]));

    editor.save_again();
    assert_eq!(discarded, Err(Code::IoError));
    repository.assert_file_content("draft", "edited\nsaved again\n");
}

#[test]
fn discarding_an_untracked_file_keeps_it_until_it_is_closed() {
    let repository = committed("kept", "base");
    repository.write("draft", "new");
    let draft = repository.repo_path().join("draft");
    let reader = fs::File::open(&draft).unwrap();

    let while_open = code(discard_paths(&repository.repo(), &["draft".into()]));
    drop(reader);
    let once_closed = code(discard_paths(&repository.repo(), &["draft".into()]));

    assert_eq!((while_open, once_closed), (Err(Code::IoError), Ok(())));
    assert!(!draft.exists());
}

#[test]
fn discarding_the_whole_list_keeps_the_open_file_and_discards_the_others() {
    let repository = committed("kept", "base");
    repository.write("draft", "new\n");
    repository.write("other", "new");
    let editor = OpenEditor::on(&repository.repo_path().join("draft"));

    let refused = discard_the_whole_list(&repository).unwrap_err();

    editor.save_again();
    assert_eq!(refused.code, Code::IoError);
    assert!(refused.message.contains("draft"), "{}", refused.message);
    repository.assert_file_content("draft", "new\nsaved again\n");
    assert_eq!(repository.changed_paths().unstaged, ["draft"]);
}
