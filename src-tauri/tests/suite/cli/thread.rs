use trunk_git::commit_id::CommitId;
use trunk_review::target::Target;
use trunk_review::test_review::Comment;

use crate::cli::fixtures::output::{parts_missing_from, section_of};
use crate::cli::fixtures::reviewed::Reviewed;

#[test]
fn prints_the_comment_its_place_its_replies_and_what_the_agent_may_do() {
    let repo = Reviewed::new();
    let thread = repo.comment_on_a_line("please rename this");
    repo.agent_reply(&thread, "renamed it");

    let printed = repo.printed_by(&["thread", thread.as_str()]);

    let parts = [
        "a.txt:L3-L5",
        "after",
        "aaaaaaa",
        "let four = 4;",
        "please rename this",
        "**Agent reply:**",
        "renamed it",
        "State: open",
        "You can: reply, address",
    ];
    assert_eq!(parts_missing_from(&printed, &parts), [""; 0], "{printed}");
}

#[test]
fn prints_the_section_the_document_has_for_it() {
    let repo = Reviewed::new();
    let thread = repo.comment_on_a_line("please rename this");
    repo.agent_reply(&thread, "renamed it");

    let printed = repo.printed_by(&["thread", thread.as_str()]);

    let section = section_of(&printed);
    let document = repo.printed_by(&["show", repo.sent.as_str()]);
    let parts = ["please rename this", "renamed it"];
    assert_eq!(parts_missing_from(section, &parts), [""; 0], "{section}");
    assert!(document.contains(section), "{section}\n---\n{document}");
}

#[test]
fn answers_a_thread_of_an_unsent_review_as_nobodys() {
    let repo = Reviewed::new();
    let unsent = repo.comment_in(&repo.unsent, Comment::saying("not sent").held());

    repo.assert_answered_as_nobodys(unsent.as_str(), &["thread", unsent.as_str()]);
}

mod prints_the_text_of_a_comment {
    use super::*;

    fn assert_prints_its_text(target: Target) {
        let repo = Reviewed::new();
        let thread = repo.comment(Comment::saying("what it says").on(target));

        let printed = repo.printed_by(&["thread", thread.as_str()]);

        let section = section_of(&printed);
        let parts = ["**Reviewer:**", "what it says"];
        assert_eq!(parts_missing_from(section, &parts), [""; 0], "{section}");
    }

    #[test]
    fn on_a_commit() {
        assert_prints_its_text(Target::Commit(CommitId::repeating('b')));
    }

    #[test]
    fn on_nothing() {
        assert_prints_its_text(Target::None);
    }
}
