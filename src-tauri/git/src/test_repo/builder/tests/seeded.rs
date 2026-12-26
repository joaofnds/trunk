use crate::test_repo::builder::RepositoryBuilder;

pub(super) fn every_seed_step(builder: &mut RepositoryBuilder) -> &mut RepositoryBuilder {
    builder
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "work")
        .with_commit("Feature work")
        .checkout("main")
        .with_file("README.md", "hello again")
        .with_commit("Main work")
        .merge("feature")
        .with_remote("origin")
        .with_pushed("origin", "main")
        .with_stash(Some("parked"))
}
