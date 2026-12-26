mod crate_modules;
mod rings;

use crate_modules::{CrateModules, names_in};

use rings::{code_names_paths, modules_form_no_ring, path, rings_of};

modules_form_no_ring! {
    the_application_has_no_ring: "src/lib.rs";
    the_git_plumbing_has_no_ring: "git/src/lib.rs";
    the_review_domain_has_no_ring: "review/src/lib.rs";
    the_terminal_app_has_no_ring: "tui/src/lib.rs";
    the_repository_watch_has_no_ring: "watch/src/lib.rs";
}

#[test]
fn modules_that_import_each_other_form_a_ring() {
    let rings = rings_of(
        &["asset", "state"],
        [("asset", "state::read"), ("state", "asset::Kind")],
    );

    assert_eq!(rings, ["asset -> state", "state -> asset"]);
}

#[test]
fn modules_inside_a_group_form_one_too() {
    let rings = rings_of(
        &["history", "history::blame", "history::git"],
        [
            ("history::blame", "history::git::run"),
            ("history::git", "history::blame::Blame"),
        ],
    );

    assert_eq!(
        rings,
        [
            "history::blame -> history::git",
            "history::git -> history::blame"
        ]
    );
}

#[test]
fn a_module_that_uses_what_its_group_holds_forms_none() {
    let rings = rings_of(
        &["history", "history::blame"],
        [
            ("history", "history::blame::read"),
            ("history::blame", "history::Lines"),
        ],
    );

    assert_eq!(rings, Vec::<String>::new());
}

code_names_paths! {
    a_path_from_the_root_is_named_whole:
        "fn f() { crate::state::read(); }" in "asset" names ["state::read"];
    each_path_in_a_grouped_import_is_named:
        "use crate::{asset, state::{A, B}};" in "diff" names ["asset", "state::A", "state::B"];
    a_path_that_climbs_starts_where_it_stands:
        "use super::super::state::A;" in "history::blame" names ["state::A"];
    a_path_that_climbs_part_of_the_way_stays_in_its_group:
        "use super::git::Run;" in "history::blame" names ["history::git::Run"];
    everything_a_module_holds_is_named_as_the_module:
        "use crate::state::*;" in "asset" names ["state"];
    a_path_inside_a_macro_is_named:
        "fn f() { list![crate::state::read]; }" in "asset" names ["state::read"];
}
