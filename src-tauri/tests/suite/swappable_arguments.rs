//! No shipped function takes two arguments a call could swap and still compile.

mod signatures;

use signatures::{swappable_in, swappable_in_the_workspace};

#[test]
fn no_shipped_function_takes_arguments_a_call_could_swap() {
    let found = swappable_in_the_workspace();

    assert!(
        found.is_empty(),
        "these take two arguments of one type side by side, so a call that swaps them \
         compiles. Take a struct that names them, or give each a type of its own: {found:#?}"
    );
}

macro_rules! finds {
    ($($name:ident: $source:literal gives $found:expr;)*) => {$(
        #[test]
        fn $name() {
            assert_eq!(swappable_in($source), $found);
        }
    )*};
}

const NONE: [&str; 0] = [];

finds! {
    two_arguments_of_one_type_side_by_side:
        "fn copy(from: &Path, to: &Path) {}" gives ["copy(from, to)"];
    two_that_differ_only_in_a_lifetime:
        "fn copy<'a>(from: &'a str, to: &str) {}" gives ["copy(from, to)"];
    two_numbers:
        "fn place(target: usize, min: usize) {}" gives ["place(target, min)"];
    a_method_past_its_receiver:
        "impl A { fn copy(&self, from: u8, to: u8) {} }" gives ["copy(from, to)"];
    a_method_a_trait_declares:
        "trait A { fn copy(&self, from: u8, to: u8); }" gives ["copy(from, to)"];
    a_function_inside_another:
        "fn outer() { fn copy(from: u8, to: u8) {} }" gives ["copy(from, to)"];
    every_pair_of_three:
        "fn mix(red: u8, green: u8, blue: u8) {}" gives ["mix(red, green)", "mix(green, blue)"];
    nothing_in_arguments_of_two_types:
        "fn read(path: &Path, limit: u64) {}" gives NONE;
    nothing_in_a_value_and_a_list_of_such_values:
        "fn insert(byte: &u8, bytes: &[u8]) {}" gives NONE;
    nothing_in_two_of_one_type_kept_apart:
        "fn copy(from: &Path, limit: u64, to: &Path) {}" gives NONE;
    nothing_in_a_pair_whose_order_is_a_convention:
        "fn compare(old: &str, new: &str) {}" gives NONE;
    nothing_in_a_conventional_pair_with_one_ending:
        "fn mark(start_line: u32, end_line: u32) {}" gives NONE;
    a_conventional_pair_the_wrong_way_round:
        "fn compare(new: &str, old: &str) {}" gives ["compare(new, old)"];
    nothing_in_a_command_the_window_calls_by_name:
        "#[tauri::command] fn rename(old_name: String, target: String) {}" gives NONE;
    nothing_in_a_signature_another_trait_fixes:
        "impl Visit for A { fn copy(&self, from: u8, to: u8) {} }" gives NONE;
    nothing_only_a_test_build_compiles:
        "#[cfg(test)] mod tests { fn copy(from: u8, to: u8) {} }" gives NONE;
}
