mod cases;
mod declarations;

use declarations::{text_paths_in, text_paths_in_the_workspace};

use cases::finds;

#[test]
fn no_shipped_code_keeps_a_files_path_as_text() {
    let found = text_paths_in_the_workspace();

    assert!(
        found.is_empty(),
        "git allows any bytes in a file name, and text loses the ones that are not UTF-8. Take a \
         GitPath, or a ShownPath where the path is only shown: {found:#?}"
    );
}

const NONE: [&str; 0] = [];

finds! {
    an_argument:
        "fn read(file_path: &str) {}" gives ["file_path: & str"];
    an_argument_with_a_lifetime:
        "fn read<'a>(file_path: &'a str) {}" gives ["file_path: & 'a str"];
    an_owned_argument:
        "fn read(file_path: String) {}" gives ["file_path: String"];
    a_method:
        "impl A { fn read(&self, file_path: &str) {} }" gives ["file_path: & str"];
    a_method_a_trait_declares:
        "trait A { fn read(&self, file_path: &str); }" gives ["file_path: & str"];
    a_field:
        "struct A { new_path: String }" gives ["new_path: String"];
    a_field_of_a_variant:
        "enum A { Moved { new_path: String } }" gives ["new_path: String"];
    a_path_that_may_be_absent:
        "struct A { old_path: Option<String> }" gives ["old_path: Option < String >"];
    a_list_of_paths:
        "fn stage(file_paths: &[String]) {}" gives ["file_paths: & [String]"];
    nothing_in_a_path_of_its_own_type:
        "fn read(file_path: &GitPath) {}" gives NONE;
    nothing_in_raw_bytes:
        "fn read(file_path: &[u8]) {}" gives NONE;
    nothing_in_text_sent_beside_its_bytes:
        "struct A { old_path: String, old_path_bytes: Option<Vec<u8>> }" gives NONE;
    nothing_in_text_that_is_no_files_path:
        "fn open(name: &str) {}" gives NONE;
    nothing_only_a_test_build_compiles:
        "#[cfg(test)] mod tests { fn read(file_path: &str) {} }" gives NONE;
}
