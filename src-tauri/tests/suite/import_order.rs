mod cases;
mod misplaced;

use cases::finds;
use misplaced::{misplaced_in, misplaced_in_the_workspace};

#[test]
fn every_file_opens_with_its_modules_and_then_its_imports_in_three_groups() {
    let misplaced = misplaced_in_the_workspace();

    assert!(
        misplaced.is_empty(),
        "a file opens with the modules it declares, then what it imports from the standard \
         library, from other crates and from its own, in that order, with one empty line between \
         the groups and none inside one: {misplaced:#?}"
    );
}

const NONE: [usize; 0] = [];

finds! {
    an_own_import_over_another_crates:
        "use crate::a;\n\nuse serde::B;" gives [3];
    another_crates_import_over_the_standard_librarys:
        "use serde::A;\n\nuse std::io;" gives [3];
    a_module_under_an_import:
        "use std::io;\n\nmod a;" gives [3];
    two_groups_with_no_empty_line_between:
        "use std::io;\nuse serde::A;" gives [2];
    modules_with_no_empty_line_under_them:
        "mod a;\nuse std::io;" gives [2];
    an_empty_line_inside_a_group:
        "use std::io;\n\nuse std::fs;" gives [3];
    an_own_import_behind_one_the_file_passes_on:
        "use crate::a;\n\npub use crate::b;\n\nuse serde::C;" gives [5];
    nothing_in_three_groups_in_order:
        "mod a;\n\nuse std::io;\n\nuse serde::B;\n\nuse super::C;\nuse crate::d;\nuse a::E;" gives NONE;
    nothing_in_a_type_whose_choices_are_imported:
        "use serde::B;\n\nuse crate::Side;\nuse Side::{Ours, Theirs};" gives NONE;
    nothing_in_the_tests_a_file_ends_with:
        "use std::io;\n\nfn a() {}\n\n#[cfg(test)]\nmod tests;" gives NONE;
}
