use crate::background_fetch::fixtures::harness::Harness;
use crate::background_fetch::fixtures::remotes::remote_outcome;
use crate::background_fetch::fixtures::submodule::Submodule;

pub(super) fn fetched() -> Submodule {
    let submodule = Submodule::fetched_with_its_parent();
    submodule.repack_whenever_git_may();
    let mut harness = Harness::setup();
    harness.open(submodule.parent.clone.path());

    let report = harness.fetch(submodule.parent.clone.path());

    assert_eq!(remote_outcome(&report, "origin")["outcome"], "changed");

    submodule
}
