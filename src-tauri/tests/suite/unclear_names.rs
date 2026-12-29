mod abbreviations;
mod cases;
mod declared;
mod unclear;

use abbreviations::Abbreviations;
use unclear::{unclear_in, unclear_in_the_workspace};

use cases::finds;

#[test]
fn every_name_says_what_it_holds() {
    let unclear = unclear_in_the_workspace();

    assert!(
        unclear.is_empty(),
        "a name is read far more often than it is written, so spell each of these out: \
         {unclear:#?}"
    );
}

const NONE: [&str; 0] = [];

finds! {
    a_variable:
        "fn save() { let ctx = open(); }" gives ["ctx, write context for ctx"];
    a_parameter:
        "fn save(ctx: &Page) {}" gives ["ctx, write context for ctx"];
    a_parameter_of_a_closure:
        "fn save() { each(|ctx| ctx.close()); }" gives ["ctx, write context for ctx"];
    a_variable_inside_a_macro:
        "fn save() { assert!(all(|ctx| ctx.closed())); }" gives ["ctx, write context for ctx"];
    a_part_of_a_match:
        "fn save() { match open() { Some(ctx) => ctx.close(), None => {} } }"
        gives ["ctx, write context for ctx"];
    a_part_of_a_condition:
        "fn save() { if let Some(ctx) = open() { ctx.close(); } }"
        gives ["ctx, write context for ctx"];
    a_field:
        "struct Page { ctx: String }" gives ["ctx, write context for ctx"];
    a_function:
        "fn ctx() {}" gives ["ctx, write context for ctx"];
    a_method:
        "impl Page { fn ctx(&self) {} }" gives ["ctx, write context for ctx"];
    a_method_a_trait_asks_for:
        "trait Page { fn ctx(&self); }" gives ["ctx, write context for ctx"];
    a_module:
        "mod ctx {}" gives ["ctx, write context for ctx"];
    a_constant:
        "const PAGE_CTX: u8 = 1;" gives ["PAGE_CTX, write context for ctx"];
    a_static:
        "static PAGE_CTX: u8 = 1;" gives ["PAGE_CTX, write context for ctx"];
    a_constant_of_a_type:
        "impl Page { const PAGE_CTX: u8 = 1; }" gives ["PAGE_CTX, write context for ctx"];
    a_short_word_in_the_middle_of_a_name:
        "fn save(page_ctx_id: u8) {}" gives ["page_ctx_id, write context for ctx"];
    nothing_in_a_whole_word_that_starts_with_one:
        "fn save(contexts: u8) {}" gives NONE;
    nothing_in_a_use_of_one:
        "fn save(page: Page) { page.ctx.close(); }" gives NONE;
    nothing_in_a_method_whose_name_a_trait_chose:
        "impl Page for A { fn ctx(&self, ctx: u8) {} }" gives NONE;
    a_variable_in_a_method_whose_name_a_trait_chose:
        "impl Page for A { fn save(&self) { let ctx = 1; } }" gives ["ctx, write context for ctx"];
    nothing_in_a_conversion_named_for_the_type_it_gives:
        "impl Page { fn as_str(&self) -> &str {} }" gives NONE;
    a_letter_that_lives_longer_than_three_lines:
        "fn save(p: u8) {\nopen(p);\nclose(p);\n}" gives ["p, lives longer than 3 lines"];
    a_letter_of_a_long_loop:
        "fn save() { for p in a {\nopen(p);\nclose(p);\n} }" gives ["p, lives longer than 3 lines"];
    a_letter_of_a_long_condition:
        "fn save() { if let Some(p) = a {\nopen(p);\nclose(p);\n} }"
        gives ["p, lives longer than 3 lines"];
    a_letter_of_a_field:
        "struct Page { p: u8 }" gives ["p, lives longer than 3 lines"];
    nothing_in_a_letter_that_lives_three_lines:
        "fn save() { for p in a {\nopen(p);\n} }" gives NONE;
    nothing_in_the_places_of_a_point:
        "struct Point { x: u8, y: u8 }" gives NONE;
}
