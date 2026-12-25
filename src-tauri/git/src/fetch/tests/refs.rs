use super::fixtures::FetchFixture;
use crate::error::Code;
use crate::fetch::applicable_remotes;

#[test]
fn a_fetch_brings_the_branches_the_tags_and_the_head_of_the_remote() {
    let fixture = FetchFixture::new();

    fixture.fetch().unwrap();

    assert_eq!(fixture.fetched_main(), Some(fixture.first));
    assert_eq!(fixture.local_ref("refs/tags/v1"), Some(fixture.first));
    let head = fixture
        .local
        .find_reference("refs/remotes/origin/HEAD")
        .unwrap();
    assert_eq!(
        head.symbolic_target().unwrap(),
        Some("refs/remotes/origin/main")
    );
}

#[test]
fn fetching_every_remote_leaves_out_the_ones_set_to_be_skipped() {
    let fixture = FetchFixture::new();
    fixture.add_remote("skipped", &fixture.remote);
    fixture.configure("remote.skipped.skipFetchAll", "true");

    let remotes = applicable_remotes(&fixture.local).unwrap();

    assert_eq!(remotes, ["origin"]);
}

#[test]
fn a_skip_setting_that_is_no_boolean_is_an_error() {
    let fixture = FetchFixture::new();
    fixture.configure("remote.origin.skipFetchAll", "sometimes");

    assert!(applicable_remotes(&fixture.local).is_err());
}

#[test]
fn a_relative_url_starts_at_the_open_worktree() {
    let fixture = FetchFixture::new();
    fixture.move_remote_to("../remote.git");

    fixture.fetch().unwrap();

    assert_eq!(fixture.fetched_main(), Some(fixture.first));
}

#[test]
fn a_url_is_rewritten_before_its_transport_is_chosen() {
    let fixture = FetchFixture::new();
    fixture.move_remote_to("fixture:remote");
    let path = fixture.remote.path().to_str().unwrap();
    fixture.configure(&format!("url.{path}.insteadOf"), "fixture:remote");

    fixture.fetch().unwrap();

    assert_eq!(fixture.fetched_main(), Some(fixture.first));
}

#[test]
fn a_branch_deleted_on_the_remote_is_pruned_from_where_it_was_fetched_to() {
    let fixture = FetchFixture::new();
    fixture.set_remote_ref("refs/heads/obsolete", fixture.first);
    fixture.fetch_only("+refs/heads/*:refs/custom/*");
    fixture.fetch().unwrap();
    fixture.delete_remote_ref("refs/heads/obsolete");

    fixture.fetch().unwrap();

    assert_eq!(fixture.local_ref("refs/custom/obsolete"), None);
    assert_eq!(fixture.local_ref("refs/custom/main"), Some(fixture.first));
    assert_eq!(fixture.local_ref("refs/tags/v1"), Some(fixture.first));
}

mod when_the_remote_branch_was_rewound {
    use super::*;

    #[test]
    fn a_local_branch_it_is_fetched_to_stays() {
        let fixture = FetchFixture::new();
        let second = fixture.advance();
        fixture.fetch().unwrap();
        fixture.set_local_ref("refs/heads/tracking", second);
        fixture.fetch_only("refs/heads/main:refs/heads/tracking");
        fixture.set_remote_ref("refs/heads/main", fixture.first);

        let refusal = fixture.refusal();

        assert_eq!(refusal, Code::GitNotFastForward);
        assert_eq!(fixture.local_ref("refs/heads/tracking"), Some(second));
    }

    #[test]
    fn a_ref_that_is_no_branch_or_tag_follows_it() {
        let fixture = FetchFixture::new();
        fixture.advance();
        fixture.fetch_only("refs/heads/main:refs/custom/main");
        fixture.fetch().unwrap();
        fixture.set_remote_ref("refs/heads/main", fixture.first);

        fixture.fetch().unwrap();

        assert_eq!(fixture.local_ref("refs/custom/main"), Some(fixture.first));
    }
}
