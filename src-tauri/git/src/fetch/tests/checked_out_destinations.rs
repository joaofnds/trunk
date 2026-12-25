use super::fixtures::{FetchFixture, outcome_once_downloaded, refusal, request_in};
use crate::error::Code;
use crate::test_repo::HeldMode;
use std::fs;

fn fetching_into(fixture: &FetchFixture, branch: &str) {
    fixture.fetch_only(&format!("+refs/heads/main:refs/heads/{branch}"));
    fixture.advance();
}

#[track_caller]
fn assert_refused(fixture: &FetchFixture, branch: &str) {
    assert_eq!(fixture.refusal(), Code::FetchDestinationCheckedOut);
    assert_eq!(
        fixture.local_ref(&format!("refs/heads/{branch}")),
        Some(fixture.first)
    );
}

#[test]
fn the_branch_checked_out_here_is_refused_before_anything_is_written() {
    let fixture = FetchFixture::fetched();
    fixture.set_local_ref("refs/heads/main", fixture.first);
    fixture.local.set_head("refs/heads/main").unwrap();
    fetching_into(&fixture, "main");
    let metadata = fixture.metadata();

    assert_refused(&fixture, "main");

    assert_eq!(fixture.metadata(), metadata);
}

#[test]
fn a_branch_checked_out_after_the_download_is_refused_before_anything_is_written() {
    let fixture = FetchFixture::fetched();
    fetching_into(&fixture, "held");
    let metadata = fixture.metadata();

    let outcome = outcome_once_downloaded(&fixture.request(), || {
        fixture.linked("held");
    });

    assert_eq!(
        outcome.result.unwrap_err().code,
        Code::FetchDestinationCheckedOut
    );
    assert_eq!(fixture.local_ref("refs/heads/held"), Some(fixture.first));
    assert_eq!(fixture.metadata(), metadata);
}

mod the_branch_of_a_linked_worktree {
    use super::*;

    #[test]
    fn is_refused() {
        let fixture = FetchFixture::fetched();
        fixture.linked("held");
        fetching_into(&fixture, "held");

        assert_refused(&fixture, "held");
    }

    #[test]
    fn is_refused_when_the_folder_of_the_worktree_is_gone() {
        let fixture = FetchFixture::fetched();
        let linked = fixture.linked("held");
        fs::remove_dir_all(linked.workdir().unwrap()).unwrap();
        fetching_into(&fixture, "held");

        assert_refused(&fixture, "held");
    }

    #[test]
    fn is_refused_when_its_head_has_no_space_after_the_colon() {
        let fixture = FetchFixture::fetched();
        let linked = fixture.linked("held");
        fs::write(linked.path().join("HEAD"), "ref:refs/heads/held\n").unwrap();
        fetching_into(&fixture, "held");

        assert_refused(&fixture, "held");
    }

    #[test]
    fn is_refused_when_its_head_cannot_be_read() {
        let fixture = FetchFixture::fetched();
        let head = fixture.linked("held").path().join("HEAD");
        let _unreadable = HeldMode::new(&head, 0o000, 0o644);
        fetching_into(&fixture, "held");

        assert_refused(&fixture, "held");
    }
}

/// A step that rewrites a branch detaches HEAD and moves the branch when it is done.
mod a_branch_being_worked_on {
    use super::*;
    use std::path::Path;

    fn detach(git_dir: &Path, fixture: &FetchFixture) {
        fs::write(git_dir.join("HEAD"), format!("{}\n", fixture.first)).unwrap();
    }

    fn start_rebasing(git_dir: &Path, backend: &str, branch: &str) {
        let state = git_dir.join(backend);
        fs::create_dir(&state).unwrap();
        fs::write(state.join("head-name"), format!("refs/heads/{branch}\n")).unwrap();
    }

    #[test]
    fn is_refused_while_a_linked_worktree_rebases_it() {
        let fixture = FetchFixture::fetched();
        let linked = fixture.linked("held");
        detach(linked.path(), &fixture);
        start_rebasing(linked.path(), "rebase-merge", "held");
        fetching_into(&fixture, "held");

        assert_refused(&fixture, "held");
    }

    #[test]
    fn is_refused_while_a_linked_worktree_rebases_it_with_the_apply_backend() {
        let fixture = FetchFixture::fetched();
        let linked = fixture.linked("held");
        detach(linked.path(), &fixture);
        start_rebasing(linked.path(), "rebase-apply", "held");
        fetching_into(&fixture, "held");

        assert_refused(&fixture, "held");
    }

    #[test]
    fn is_refused_while_the_rebase_of_another_branch_will_move_it() {
        let fixture = FetchFixture::fetched();
        let linked = fixture.linked("top");
        fixture.set_local_ref("refs/heads/held", fixture.first);
        detach(linked.path(), &fixture);
        start_rebasing(linked.path(), "rebase-merge", "top");
        let unmoved = git2::Oid::ZERO_SHA1;
        fs::write(
            linked.path().join("rebase-merge/update-refs"),
            format!("refs/heads/held\n{}\n{unmoved}\n", fixture.first),
        )
        .unwrap();
        fetching_into(&fixture, "held");

        assert_refused(&fixture, "held");
    }

    #[test]
    fn is_refused_while_a_linked_worktree_bisects_it() {
        let fixture = FetchFixture::fetched();
        let linked = fixture.linked("held");
        detach(linked.path(), &fixture);
        fs::write(linked.path().join("BISECT_START"), "held\n").unwrap();
        fetching_into(&fixture, "held");

        assert_refused(&fixture, "held");
    }

    #[test]
    fn is_refused_from_a_linked_worktree_while_the_main_one_rebases_it() {
        let fixture = FetchFixture::fetched();
        let linked = fixture.linked("linked");
        fixture.set_local_ref("refs/heads/held", fixture.first);
        detach(fixture.local.path(), &fixture);
        start_rebasing(fixture.local.path(), "rebase-merge", "held");
        fetching_into(&fixture, "held");

        let refusal = refusal(&request_in(&linked));

        assert_eq!(refusal, Code::FetchDestinationCheckedOut);
        assert_eq!(fixture.local_ref("refs/heads/held"), Some(fixture.first));
    }
}

mod another_branch_is_fetched {
    use super::*;

    #[test]
    fn while_the_folder_of_a_linked_worktree_is_gone() {
        let fixture = FetchFixture::fetched();
        let linked = fixture.linked("gone");
        fs::remove_dir_all(linked.workdir().unwrap()).unwrap();
        let second = fixture.advance();

        fixture.fetch().unwrap();

        assert_eq!(fixture.fetched_main(), Some(second));
    }

    #[test]
    fn while_the_head_of_a_linked_worktree_cannot_be_read() {
        let fixture = FetchFixture::fetched();
        let head = fixture.linked("sealed").path().join("HEAD");
        let _unreadable = HeldMode::new(&head, 0o000, 0o644);
        let second = fixture.advance();

        fixture.fetch().unwrap();

        assert_eq!(fixture.fetched_main(), Some(second));
    }
}
