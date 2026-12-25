use super::fixtures::{
    FetchFixture, bare_repository, commit_to_main, fetch, metadata_of, refusal, request_in,
};
use crate::error::Code;
use crate::fetch::{FetchRequest, execute_repository, fetch_head};
use std::fs;

fn appending(fixture: &FetchFixture) -> FetchRequest {
    FetchRequest {
        append_fetch_head: true,
        ..fixture.request()
    }
}

#[test]
fn a_fetch_reports_that_it_wrote_metadata() {
    let outcome = FetchFixture::new().outcome();

    outcome.result.unwrap();
    assert!(outcome.metadata_written);
}

#[test]
fn a_fetch_refused_before_it_starts_leaves_the_metadata() {
    let fixture = FetchFixture::fetched();
    let metadata = fixture.metadata();
    fixture.also_fetch("^refs/heads/private");

    let outcome = fixture.outcome();

    assert_eq!(outcome.result.unwrap_err().code, Code::UnsupportedTransport);
    assert!(!outcome.metadata_written);
    assert_eq!(fixture.metadata(), metadata);
}

#[test]
fn a_second_remote_adds_to_the_metadata_of_the_first() {
    let fixture = FetchFixture::fetched();
    let first = fixture.metadata();
    fixture.add_remote("backup", &fixture.remote);

    fetch(&FetchRequest {
        remote: "backup".into(),
        ..appending(&fixture)
    })
    .unwrap();

    let both = fixture.metadata();
    let second = both.strip_prefix(&first).expect("the first remote is kept");
    assert!(second.contains(&fixture.first.to_string()), "{second}");
}

#[test]
fn the_metadata_of_an_earlier_remote_outlives_a_failed_update() {
    let fixture = FetchFixture::new();
    let earlier = bare_repository(fixture.directory.path().join("earlier.git"));
    commit_to_main(&earlier, "earlier remote");
    fixture.add_remote("earlier", &earlier);
    fetch(&FetchRequest {
        remote: "earlier".into(),
        ..fixture.request()
    })
    .unwrap();
    let metadata = fixture.metadata();
    fixture.set_remote_ref("refs/tags/v2", fixture.first);
    fs::write(fixture.local.path().join("refs/tags/v2.lock"), b"occupied").unwrap();

    let refusal = refusal(&appending(&fixture));

    assert_eq!(refusal, Code::GitError);
    assert!(metadata.contains("earlier.git"), "{metadata}");
    assert!(fixture.metadata().starts_with(&metadata));
}

#[test]
fn metadata_the_disk_refuses_says_why() {
    let fixture = FetchFixture::new();
    let occupied = fixture.local.path().join("FETCH_HEAD");
    fs::create_dir(&occupied).unwrap();
    let why = fs::read(&occupied).unwrap_err();

    let refused = fetch(&appending(&fixture)).unwrap_err();

    assert_eq!(
        refused.message,
        format!("could not preserve fetch metadata: {why}")
    );
}

#[test]
fn metadata_was_written_even_when_the_earlier_part_cannot_be_put_back() {
    let fixture = FetchFixture::fetched();
    let second = fixture.advance();

    let outcome = execute_repository(
        &fixture.local,
        &appending(&fixture),
        || Ok(()),
        |_, _| Err(fetch_head::unpreserved("the disk is full")),
    )
    .unwrap();

    assert_eq!(outcome.result.unwrap_err().code, Code::FetchMetadata);
    assert!(outcome.metadata_written);
    assert_eq!(fixture.fetched_main(), Some(second));
}

#[test]
fn each_worktree_keeps_its_own_metadata_and_private_refs() {
    let fixture = FetchFixture::fetched();
    let linked = fixture.linked("linked");
    fixture.fetch_only("+refs/heads/main:refs/worktree/from-origin");
    fixture.fetch().unwrap();
    let metadata = fixture.metadata();
    let second = fixture.advance();

    fetch(&request_in(&linked)).unwrap();

    assert_eq!(
        fixture.local_ref("refs/worktree/from-origin"),
        Some(fixture.first)
    );
    assert_eq!(
        linked.refname_to_id("refs/worktree/from-origin").unwrap(),
        second
    );
    assert_eq!(fixture.metadata(), metadata);
    assert!(metadata_of(&linked).contains(&second.to_string()));
}
