use super::fixtures::{FetchFixture, Gate, HttpRemote};
use crate::error::Code;
use git2::Oid;

// A refused ref keeps its place, and every other ref of the same fetch still moves.

/// Moves the remote's `main` and the tag `v1` with it, which the fetch refuses.
fn move_the_tag(fixture: &FetchFixture) -> Oid {
    let second = fixture.advance();
    fixture.set_remote_ref("refs/tags/v1", second);

    second
}

mod when_a_tag_is_refused {
    use super::*;

    #[test]
    fn the_branches_and_the_other_tags_move() {
        let fixture = FetchFixture::fetched();
        let second = move_the_tag(&fixture);
        fixture.set_remote_ref("refs/tags/v2", second);

        let refusal = fixture.refusal();

        assert_eq!(refusal, Code::FetchTagConflict);
        assert_eq!(fixture.local_ref("refs/tags/v1"), Some(fixture.first));
        assert_eq!(fixture.fetched_main(), Some(second));
        assert_eq!(fixture.local_ref("refs/tags/v2"), Some(second));
    }

    #[test]
    fn a_branch_deleted_on_the_remote_is_pruned() {
        let fixture = FetchFixture::new();
        fixture.set_remote_ref("refs/heads/gone", fixture.first);
        fixture.fetch().unwrap();
        fixture.delete_remote_ref("refs/heads/gone");
        move_the_tag(&fixture);

        let refusal = fixture.refusal();

        assert_eq!(refusal, Code::FetchTagConflict);
        assert_eq!(fixture.local_ref("refs/remotes/origin/gone"), None);
    }

    #[test]
    fn the_metadata_names_what_was_fetched_and_marks_none_of_it_for_a_merge() {
        let fixture = FetchFixture::fetched();
        let second = move_the_tag(&fixture);

        let outcome = fixture.outcome();

        assert_eq!(outcome.result.unwrap_err().code, Code::FetchTagConflict);
        assert!(outcome.metadata_written);
        let remote = fixture.remote.path().display().to_string();
        assert_eq!(
            fixture.metadata().lines().collect::<Vec<_>>(),
            [
                format!("{second}\tnot-for-merge\tbranch 'main' of {remote}"),
                format!("{second}\tnot-for-merge\ttag 'v1' of {remote}"),
            ]
        );
    }

    #[test]
    fn the_metadata_marks_the_upstream_of_the_checked_out_branch_for_a_merge() {
        let fixture = FetchFixture::new();
        fixture.set_remote_ref("refs/heads/beside", fixture.first);
        fixture.fetch().unwrap();
        fixture.local.set_head("refs/heads/main").unwrap();
        fixture.configure("branch.main.remote", "origin");
        fixture.configure("branch.main.merge", "refs/heads/main");
        let second = move_the_tag(&fixture);

        let refusal = fixture.refusal();

        assert_eq!(refusal, Code::FetchTagConflict);
        let metadata = fixture.metadata();
        let (main, beside) = (
            format!("{second}\t\tbranch 'main' of "),
            format!("{}\tnot-for-merge\tbranch 'beside' of ", fixture.first),
        );
        assert!(metadata.contains(&main), "{metadata}");
        assert!(metadata.contains(&beside), "{metadata}");
    }

    #[test]
    fn the_metadata_marks_a_head_that_is_fetched_nowhere_for_a_merge() {
        let fixture = FetchFixture::fetched();
        let second = move_the_tag(&fixture);
        fixture.fetch_only("HEAD");

        let outcome = fixture.outcome();

        assert_eq!(outcome.result.unwrap_err().code, Code::FetchTagConflict);
        assert!(outcome.metadata_written);
        let metadata = fixture.metadata();
        let (head, tag) = (
            format!("{second}\t\t"),
            format!("\n{second}\tnot-for-merge\ttag 'v1'"),
        );
        assert!(metadata.starts_with(&head), "{metadata}");
        assert!(metadata.contains(&tag), "{metadata}");
        assert_eq!(fixture.local_ref("refs/tags/v1"), Some(fixture.first));
    }

    #[test]
    fn the_branches_move_over_http() {
        let fixture = FetchFixture::fetched();
        let second = fixture.advance();
        let http = HttpRemote::new(&fixture.remote, second, Gate::Open);
        fixture.move_remote_to(&http.url());

        let outcome = fixture.outcome();

        assert_eq!(outcome.result.unwrap_err().code, Code::FetchTagConflict);
        assert!(outcome.metadata_written);
        assert_eq!(fixture.fetched_main(), Some(second));
        assert_eq!(fixture.local_ref("refs/tags/v1"), Some(fixture.first));
    }
}

#[test]
fn a_refused_local_branch_leaves_the_other_refs_to_move() {
    let fixture = FetchFixture::fetched();
    let second = fixture.advance();
    fixture.fetch().unwrap();
    fixture.set_local_ref("refs/heads/tracking", second);
    fixture.set_remote_ref("refs/heads/stale", fixture.first);
    fixture.also_fetch("refs/heads/stale:refs/heads/tracking");
    let third = fixture.advance();
    fixture.set_remote_ref("refs/tags/v2", third);

    let refusal = fixture.refusal();

    assert_eq!(refusal, Code::GitNotFastForward);
    assert_eq!(fixture.local_ref("refs/heads/tracking"), Some(second));
    assert_eq!(fixture.fetched_main(), Some(third));
    assert_eq!(fixture.local_ref("refs/tags/v2"), Some(third));
}
