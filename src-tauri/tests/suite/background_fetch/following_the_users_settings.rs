use crate::background_fetch::fixtures::harness::Harness;
use crate::background_fetch::fixtures::remotes::{RemoteFixture, remote_outcome};
use crate::background_fetch::fixtures::submodule::Submodule;
use crate::common::program::write_program;

#[test]
fn a_remote_only_the_users_ssh_command_reaches_is_fetched() {
    let fixture = RemoteFixture::new();
    let update = fixture.advance_main();
    let programs = tempfile::tempdir().unwrap();
    let ssh = programs.path().join("ssh-of-the-user");
    write_program(
        &ssh,
        "#!/bin/sh\nfor command; do :; done\nexec sh -c \"$command\"\n",
    );
    fixture.set("core.sshCommand", ssh.to_str().unwrap());
    fixture.move_origin_to(&format!("ssh://elsewhere{}", fixture.address()));
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());

    let report = harness.fetch(fixture.clone.path());

    assert_eq!(remote_outcome(&report, "origin")["outcome"], "changed");
    assert_eq!(fixture.seen_main(), Some(update));
}

#[test]
fn a_shallow_clone_is_fetched() {
    let fixture = RemoteFixture::new();
    std::fs::write(
        fixture.clone().path().join("shallow"),
        format!("{}\n", fixture.existing),
    )
    .unwrap();
    let update = fixture.advance_main();
    let mut harness = Harness::setup();
    harness.open(fixture.clone.path());

    let report = harness.fetch(fixture.clone.path());

    assert_eq!(remote_outcome(&report, "origin")["outcome"], "changed");
    assert_eq!(fixture.seen_main(), Some(update));
}

mod with_a_submodule_the_user_fetches_too {
    use super::*;

    fn fetched() -> Submodule {
        let submodule = Submodule::fetched_with_its_parent();
        submodule.repack_whenever_git_may();
        let mut harness = Harness::setup();
        harness.open(submodule.parent.clone.path());

        let report = harness.fetch(submodule.parent.clone.path());

        assert_eq!(remote_outcome(&report, "origin")["outcome"], "changed");
        submodule
    }

    #[test]
    fn the_submodule_is_fetched() {
        let submodule = fetched();

        assert_eq!(submodule.seen_main(), submodule.update);
    }

    #[test]
    fn neither_repository_is_repacked() {
        let submodule = fetched();

        assert_eq!(submodule.repacked(), [false, false]);
    }
}
