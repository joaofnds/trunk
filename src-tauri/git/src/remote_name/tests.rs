use super::*;
use crate::test_repo::TestRepository;

#[test]
fn the_configured_remotes_are_named_whole() {
    let context = TestRepository::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("origin")
        .with_remote("team/fork")
        .build();

    let mut remotes = RemoteName::configured(&context.repo()).unwrap();
    remotes.sort();

    assert_eq!(
        remotes,
        ["origin", "team/fork"].map(|name| RemoteName(name.to_owned()))
    );
}
