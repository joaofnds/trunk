mod cases;
mod misplaced;
mod words;

use misplaced::{misplaced_in, misplaced_in_the_workspace};

use cases::finds;

#[test]
fn every_helper_stands_below_the_first_function_that_calls_it() {
    let misplaced = misplaced_in_the_workspace();

    assert!(
        misplaced.is_empty(),
        "a file reads from the top down, so move each of these under its first caller: \
         {misplaced:#?}"
    );
}

const NONE: [&str; 0] = [];

finds! {
    a_helper_above_its_caller:
        "fn helper() {}\nfn caller() { helper(); }" gives ["helper"];
    a_helper_above_a_public_caller:
        "fn helper() {}\npub fn caller() { helper(); }" gives ["helper"];
    a_helper_passed_by_name:
        "fn helper() {}\nfn caller() { each(helper); }" gives ["helper"];
    a_helper_called_inside_a_macro:
        "fn helper() {}\nfn caller() { assert!(helper()); }" gives ["helper"];
    a_helper_above_a_method_that_calls_it:
        "fn helper() {}\nimpl A { fn caller() { helper(); } }" gives ["helper"];
    a_method_above_the_one_that_calls_it:
        "impl A { fn helper(&self) {}\nfn caller(&self) { self.helper(); } }" gives ["helper"];
    a_constructor_above_the_one_that_calls_it:
        "impl A { fn helper() -> Self {}\nfn caller() -> Self { Self::helper() } }" gives ["helper"];
    a_constructor_its_type_is_named_for:
        "impl A { fn helper() -> A {}\nfn caller() -> A { A::helper() } }" gives ["helper"];
    a_helper_in_a_module_of_the_file:
        "mod a { fn helper() {}\nfn caller() { helper(); } }" gives ["helper"];
    nothing_in_a_helper_below_its_caller:
        "fn caller() { helper(); }\nfn helper() {}" gives NONE;
    nothing_in_a_helper_between_two_callers:
        "fn caller() { helper(); }\nfn helper() {}\nfn other() { helper(); }" gives NONE;
    nothing_in_a_helper_that_calls_itself:
        "fn caller() { helper(); }\nfn helper() { helper(); }" gives NONE;
    nothing_in_a_function_other_files_call:
        "pub(super) fn helper() {}\nfn caller() { helper(); }" gives NONE;
    nothing_in_a_method_called_above_on_another_value:
        "impl A { fn caller(a: &A) { a.helper(); }\nfn helper(&self) {}\nfn other(&self) { self.helper(); } }" gives NONE;
    nothing_in_a_method_whose_name_another_type_shares:
        "impl A { fn helper(&self) {}\nfn caller(&self) { self.other.helper(); } }" gives NONE;
    nothing_in_two_functions_that_call_each_other:
        "fn helper() { caller(); }\nfn caller() { helper(); }" gives NONE;
    nothing_where_only_a_field_has_the_name:
        "fn helper() {}\nfn caller() { a.helper = B { helper: 1 }; }" gives NONE;
    nothing_where_only_text_has_the_name:
        "fn helper() {}\nfn caller() { say(\"the helper\"); }" gives NONE;
    nothing_where_another_type_has_the_name:
        "impl A { fn helper() {}\nfn caller() { B::helper(); } }" gives NONE;
    nothing_in_the_methods_of_a_trait:
        "impl T for A { fn helper(&self) {}\nfn caller(&self) { self.helper(); } }" gives NONE;
}
