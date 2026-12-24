//! The modules at a crate's root name each other one way, so each can be read, tested and
//! changed knowing only the ones beneath it.

mod crate_modules;

use crate_modules::{CrateModules, names_in};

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

macro_rules! code_names_modules {
    ($($name:ident: $source:literal at depth $depth:literal names $modules:expr;)*) => {$(
        #[test]
        fn $name() {
            let modules: Vec<_> = names_in($source, $depth).into_iter().collect();

            assert_eq!(modules, $modules);
        }
    )*};
}

code_names_modules! {
    a_path_from_the_root_names_its_module:
        "fn f() { crate::state::read(); }" at depth 1 names ["state"];
    each_path_in_a_grouped_import_names_its_module:
        "use crate::{asset, state::{A, B}};" at depth 1 names ["asset", "state"];
    a_path_that_climbs_to_the_root_names_its_module:
        "use super::super::state::A;" at depth 2 names ["state"];
    a_path_that_stops_below_the_root_names_none:
        "use super::sibling::A;" at depth 2 names Vec::<String>::new();
    a_path_inside_a_macro_names_its_module:
        "fn f() { list![crate::state::read]; }" at depth 1 names ["state"];
}
