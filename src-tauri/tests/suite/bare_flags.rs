mod calls;
mod cases;

use calls::{bare_flags_in, bare_flags_in_the_workspace};

use cases::finds;

#[test]
fn no_function_of_ours_is_handed_a_bare_true_or_false() {
    let found = bare_flags_in_the_workspace();

    assert!(
        found.is_empty(),
        "a bare true or false tells its reader nothing. Take a struct whose field names it, an \
         enum whose variants name the choices, or give each choice a function: {found:#?}"
    );
}

const NONE: [&str; 0] = [];

finds! {
    a_function:
        "fn show(open: bool) {} fn main() { show(true); }" gives ["show(true)"];
    a_flag_beside_other_values:
        "fn show(page: &Page, open: bool) {} fn main() { show(&page, false); }"
        gives ["show(&page, false)"];
    a_method_past_its_receiver:
        "impl Page { fn show(&self, open: bool) {} } fn main() { page.show(true); }"
        gives ["page.show(true)"];
    a_method_a_trait_declares:
        "trait Page { fn show(&self, open: bool); } fn main() { page.show(true); }"
        gives ["page.show(true)"];
    an_associated_function:
        "impl Page { fn of(open: bool) -> Self {} } fn main() { Page::of(true); }"
        gives ["Page::of(true)"];
    a_call_inside_a_macro:
        "fn show(open: bool) {} fn main() { assert!(show(true)); }" gives ["show(true)"];
    a_flag_beside_the_value_a_function_sets:
        "fn set_open(page: &Page, open: bool) {} fn main() { set_open(&page, true); }"
        gives ["set_open(&page, true)"];
    nothing_in_the_only_value_a_function_sets:
        "fn set_open(open: bool) {} fn main() { set_open(true); }" gives NONE;
    nothing_in_the_only_value_a_copy_is_made_with:
        "impl Page { fn with_open(&self, open: bool) {} } fn main() { page.with_open(true); }"
        gives NONE;
    nothing_in_a_flag_that_a_name_explains:
        "fn show(open: bool) {} fn main() { show(open); }" gives NONE;
    nothing_in_a_flag_that_a_field_explains:
        "fn show(open: bool) {} fn main() { show(Page { open: true }); }" gives NONE;
    nothing_in_a_function_of_another_crate:
        "fn show(open: bool) {} fn main() { options.nonblock(true); }" gives NONE;
    nothing_in_a_value_where_ours_takes_no_flag:
        "fn show(open: bool, page: Page) {} fn main() { show(open, true); }" gives NONE;
}
