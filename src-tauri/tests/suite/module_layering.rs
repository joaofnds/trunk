mod crate_modules;

use crate_modules::{CrateModules, Source, names_in};

macro_rules! modules_form_no_ring {
    ($($name:ident: $root:literal;)*) => {$(
        #[test]
        fn $name() {
            let rings = CrateModules::of($root).rings();

            assert!(
                rings.is_empty(),
                "these imports close a ring, so move what both sides use beneath them: {rings:#?}"
            );
        }
    )*};
}

modules_form_no_ring! {
    the_application_has_no_ring: "src/lib.rs";
    the_git_plumbing_has_no_ring: "git/src/lib.rs";
    the_review_domain_has_no_ring: "review/src/lib.rs";
    the_terminal_app_has_no_ring: "tui/src/lib.rs";
    the_repository_watch_has_no_ring: "watch/src/lib.rs";
}

fn path(written: &str) -> Vec<String> {
    written.split("::").map(str::to_owned).collect()
}

fn rings_of<const N: usize>(modules: &[&str], imports: [(&str, &str); N]) -> Vec<String> {
    let source = Source {
        modules: modules.iter().map(|module| path(module)).collect(),
        imports: imports.map(|(from, to)| (path(from), path(to))).into(),
    };

    CrateModules::importing(&source).rings()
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

macro_rules! code_names_paths {
    ($($name:ident: $source:literal in $module:literal names $paths:expr;)*) => {$(
        #[test]
        fn $name() {
            let named: Vec<String> = names_in($source.parse().unwrap(), &path($module))
                .iter()
                .map(|path| path.join("::"))
                .collect();

            assert_eq!(named, $paths);
        }
    )*};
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
