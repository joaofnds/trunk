use super::RevSpec;

#[test]
fn rev_url_token_round_trips() {
    let revs = [
        RevSpec::WorkingTree,
        RevSpec::Index,
        RevSpec::Head,
        RevSpec::Empty,
        RevSpec::Commit {
            oid: "deadbeef".repeat(5).parse().unwrap(),
        },
    ];

    let read_back = revs
        .clone()
        .map(|rev| RevSpec::from_url_token(&rev.to_url_token()).unwrap());

    assert_eq!(read_back, revs);
}

#[test]
fn rev_url_token_rejects_garbage() {
    assert!(RevSpec::from_url_token("not-a-rev").is_err());
}
