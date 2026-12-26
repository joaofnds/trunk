use super::git;

const NOT_ISOLATED: &str = "a test can read the developer's git configuration; run it through \
    cargo, which starts every test through scripts/cargo-runner.sh";

#[test]
fn libgit2_finds_no_configuration_of_the_developers() {
    assert!(git2::Config::find_global().is_err(), "{NOT_ISOLATED}");
    assert!(git2::Config::find_xdg().is_err(), "{NOT_ISOLATED}");
}

#[test]
fn git_finds_no_configuration_outside_the_repository() {
    let elsewhere = tempfile::tempdir().unwrap();

    let listed = git(elsewhere.path(), &["config", "--list", "--show-origin"]);

    assert_eq!(listed, "", "{NOT_ISOLATED}");
}
