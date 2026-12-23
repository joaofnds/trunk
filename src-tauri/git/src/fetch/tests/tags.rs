use super::fixtures::FetchFixture;
use crate::error::Code;

#[test]
fn a_tag_that_moved_on_the_remote_stays() {
    let fixture = FetchFixture::fetched();
    let second = fixture.advance();
    fixture.set_remote_ref("refs/tags/v1", second);

    let refusal = fixture.refusal();

    assert_eq!(refusal, Code::FetchTagConflict);
    assert_eq!(fixture.local_ref("refs/tags/v1"), Some(fixture.first));
}

#[test]
fn a_tag_that_moved_on_the_remote_follows_it_when_tags_are_fetched_by_force() {
    let fixture = FetchFixture::fetched();
    fixture.also_fetch("+refs/tags/*:refs/tags/*");
    let second = fixture.advance();
    fixture.set_remote_ref("refs/tags/v1", second);

    fixture.fetch().unwrap();

    assert_eq!(fixture.local_ref("refs/tags/v1"), Some(second));
}

#[test]
fn a_tag_deleted_on_the_remote_stays() {
    let fixture = FetchFixture::fetched();
    fixture.delete_remote_ref("refs/tags/v1");

    fixture.fetch().unwrap();

    assert_eq!(fixture.local_ref("refs/tags/v1"), Some(fixture.first));
}

#[test]
fn a_tag_that_a_branch_is_fetched_to_stays() {
    let fixture = FetchFixture::fetched();
    fixture.set_local_ref("refs/tags/mirror", fixture.first);
    fixture.fetch_only("refs/heads/main:refs/tags/mirror");
    fixture.advance();

    let refusal = fixture.refusal();

    assert_eq!(refusal, Code::FetchTagConflict);
    assert_eq!(fixture.local_ref("refs/tags/mirror"), Some(fixture.first));
}

#[test]
fn a_tag_that_a_commit_id_is_fetched_to_stays() {
    let fixture = FetchFixture::new();
    let second = fixture.advance();
    fixture.fetch().unwrap();
    fixture.set_local_ref("refs/tags/private", second);
    fixture.fetch_only(&format!("{}:refs/tags/private", fixture.first));

    let refusal = fixture.refusal();

    assert_eq!(refusal, Code::FetchTagConflict);
    assert_eq!(fixture.local_ref("refs/tags/private"), Some(second));
}
