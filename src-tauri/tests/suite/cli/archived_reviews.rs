use trunk_review::test_review::Comment;

use crate::cli::fixtures::reviewed::Reviewed;

fn archived() -> Reviewed {
    let repo = Reviewed::new();
    repo.archive();

    repo
}

#[test]
fn list_leaves_out_an_archived_review() {
    let repo = archived();
    repo.comment_in(&repo.unsent, Comment::saying("sent now"));

    let listed = repo.printed_by(&["list"]);

    assert_eq!(
        listed,
        format!("- {} open \"draft in progress\" (1 thread)\n", repo.unsent)
    );
}

#[test]
fn show_answers_it_as_nobodys() {
    let repo = archived();

    repo.assert_answered_as_nobodys(repo.sent.as_str(), &["show", repo.sent.as_str()]);
}

#[test]
fn thread_answers_its_threads_as_nobodys() {
    let repo = archived();

    repo.assert_answered_as_nobodys(repo.note.as_str(), &["thread", repo.note.as_str()]);
}

#[test]
fn reply_answers_its_threads_as_nobodys() {
    let repo = archived();
    let too_late = ["reply", repo.note.as_str(), "too late"];

    repo.assert_answered_as_nobodys(repo.note.as_str(), &too_late);
}

#[test]
fn address_answers_its_threads_as_nobodys() {
    let repo = archived();

    repo.assert_answered_as_nobodys(repo.note.as_str(), &["address", repo.note.as_str()]);
}
