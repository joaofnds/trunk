use trunk_git::commit_id::CommitId;
use trunk_git::error::Code;
use trunk_git::test_repo::head_commit;

use crate::reviewdb::ids::ReviewId;
use crate::target::Target;
use crate::test_review::{Comment, ReviewRepo, member};

mod of_a_review_the_agent_was_not_sent {
    use super::*;

    fn a_held_review(repo: &ReviewRepo) -> ReviewId {
        repo.hold("first note");
        repo.hold("second note");
        let review = repo.only_review().id;
        repo.add_members(&review, &[member(CommitId::repeating('a'), "a subject")]);

        review
    }

    #[test]
    fn prints_the_id_the_notes_and_the_commits() {
        let repo = ReviewRepo::empty();
        let review = a_held_review(&repo);

        let document = repo.document(&review);

        assert!(document.contains(review.as_str()), "{document}");
        assert!(document.contains("first note"), "{document}");
        assert!(document.contains("second note"), "{document}");
        assert!(document.contains("a subject"), "{document}");
    }

    #[test]
    fn leaves_out_the_agents_instructions() {
        let repo = ReviewRepo::empty();
        let review = a_held_review(&repo);

        let document = repo.document(&review);

        assert!(!document.contains("review reply"), "{document}");
    }
}

#[test]
fn a_sent_review_teaches_the_path_and_verbs_of_the_binary_that_wrote_it() {
    let repo = ReviewRepo::empty();
    repo.comment("sent note");

    let document = repo.document(&repo.only_review().id);

    let binary = std::env::current_exe().unwrap().display().to_string();
    assert!(
        document.contains(&format!("{binary} review reply")),
        "{document}"
    );
}

#[test]
fn an_archived_review_keeps_its_notes_and_leaves_out_the_cli_that_no_longer_answers_for_it() {
    let repo = ReviewRepo::empty();
    repo.comment("sent note");
    let review = repo.only_review().id;
    repo.archive(&review, 2_000);

    let document = repo.document(&review);

    assert!(document.contains("sent note"), "{document}");
    assert!(!document.contains("review reply"), "{document}");
}

#[test]
fn a_document_leaves_out_the_threads_it_was_not_asked_to_show() {
    let repo = ReviewRepo::empty();
    let shown = repo.comment("shown note");
    repo.comment("filtered note");

    let document = repo
        .document_showing(&repo.only_review().id, &[shown])
        .unwrap();

    assert!(document.contains("shown note"), "{document}");
    assert!(!document.contains("filtered note"), "{document}");
}

#[test]
fn changing_one_review_leaves_the_document_of_another_as_it_was() {
    let repo = ReviewRepo::empty();
    repo.hold("in the first");
    let first = repo.only_review().id;
    let before = repo.document(&first);

    let second = repo.start_review();
    repo.hold("in the second");
    repo.send(&second, 2_000);
    repo.rename(&second, "renamed");

    assert_eq!(repo.document(&first), before);
}

mod is_refused {
    use super::*;

    #[test]
    fn for_a_review_with_no_threads() {
        let repo = ReviewRepo::empty();
        let review = repo.create_review();

        let refusal = repo.document_showing(&review, &[]).unwrap_err();

        assert_eq!(refusal.code, Code::NoThreads);
    }

    #[test]
    fn when_none_of_the_threads_are_shown() {
        let repo = ReviewRepo::empty();
        repo.comment("filtered note");

        let refusal = repo
            .document_showing(&repo.only_review().id, &[])
            .unwrap_err();

        assert_eq!(refusal.code, Code::NoThreads);
    }

    #[test]
    fn for_a_review_that_was_deleted() {
        let repo = ReviewRepo::empty();
        let thread = repo.comment("a note");
        let review = repo.only_review().id;
        repo.delete_review(&review);

        let refusal = repo.document_showing(&review, &[thread]).unwrap_err();

        assert_eq!(refusal.code, Code::NotFound);
    }
}

mod names_the_commit_a_note_is_on {
    use super::*;

    fn heading_of_a_note_on(repo: &ReviewRepo, commit: CommitId) -> String {
        let note = Comment::saying("a note").on(Target::Commit(commit));
        let thread = repo.submit(note, 1_000);
        repo.snapshot("changed since", 2_000);

        let document = repo.document(&repo.only_review().id);

        document
            .lines()
            .find(|line| line.starts_with("### ["))
            .unwrap()
            .replace(thread.as_str(), "id")
    }

    #[test]
    fn by_its_hash_alone_when_nobody_added_it_to_the_review() {
        let repo = ReviewRepo::new();
        let head = head_commit(&repo.ctx.repo()).into();

        assert_eq!(
            heading_of_a_note_on(&repo, head),
            format!("### [id] {}: open", head.short())
        );
    }

    #[test]
    fn as_uncommitted_changes_when_it_is_a_snapshot() {
        let repo = ReviewRepo::new();
        let snapshot = repo.snapshot("two", 1_000);

        assert_eq!(
            heading_of_a_note_on(&repo, snapshot),
            format!(
                "### [id] {} -- (uncommitted changes, not a real commit): open",
                snapshot.short()
            )
        );
    }
}
