mod cases;
mod crowded;
mod unbroken;

use crowded::{crowded_in, crowded_in_the_workspace};
use unbroken::{unbroken_in, unbroken_in_the_workspace};

use cases::{finds, finds_unbroken};

#[test]
fn an_empty_line_follows_every_early_return_and_stands_over_every_result() {
    let crowded = crowded_in_the_workspace();

    assert!(
        crowded.is_empty(),
        "put an empty line after each of these, which leave early or stand over a result: {crowded:#?}"
    );
}

#[test]
fn an_empty_line_parts_the_values_a_long_body_names_from_what_it_does_with_them() {
    let unbroken = unbroken_in_the_workspace();

    assert!(
        unbroken.is_empty(),
        "each of these bodies names values and acts on them in one block. Part its steps with an \
         empty line, and where no step ends, find what the function is for: {unbroken:#?}"
    );
}

const NONE: [usize; 0] = [];

finds_unbroken! {
    a_long_body_in_one_block:
        "let a = b();\nopen(a);\nwrite(a);\nclose(a);\nshut();" gives [2];
    nothing_where_an_empty_line_parts_it:
        "let a = b();\n\nopen(a);\nwrite(a);\nclose(a);\nshut();" gives NONE;
    nothing_where_the_body_is_short:
        "let a = b();\nopen(a);\nwrite(a);\nclose(a);" gives NONE;
    nothing_where_the_body_only_acts:
        "open();\nwrite();\nclose();\nshut();\nleave();" gives NONE;
    a_long_closure_in_one_block:
        "save(|| {\nlet a = b();\nopen(a);\nwrite(a);\nclose(a);\nshut();\n});" gives [3];
}

finds! {
    a_return_with_code_right_under_it:
        "if shut {\nreturn;\n}\nwrite();" gives [4];
    a_skipped_turn_of_a_loop:
        "for a in b {\nif shut {\ncontinue;\n}\nwrite();\n}" gives [5];
    a_value_or_leave:
        "let Some(a) = b else {\nreturn;\n};\nwrite();" gives [4];
    a_block_that_ends_by_leaving:
        "if shut {\nclose();\nbreak;\n}\nwrite();" gives [5];
    a_match_with_an_arm_that_leaves:
        "match a {\nb => c(),\n_ => return,\n}\nwrite();" gives [5];
    a_match_with_an_arm_whose_block_leaves:
        "match a {\nb => c(),\n_ => {\nclose();\nreturn;\n}\n}\nwrite();" gives [8];
    a_value_from_a_match_with_an_arm_that_leaves:
        "let a = match b {\nc => d,\n_ => return,\n};\nwrite();" gives [5];
    the_first_of_two_in_a_row:
        "if shut {\nreturn;\n}\nif full {\nreturn;\n}\n\nwrite();" gives [4];
    one_a_comment_follows:
        "if shut {\nreturn;\n}\n// Saved above.\nwrite();" gives [4];
    nothing_where_an_empty_line_follows:
        "if shut {\nreturn;\n}\n\nwrite();" gives NONE;
    nothing_where_the_block_ends:
        "if shut {\nreturn;\n}" gives NONE;
    nothing_where_the_code_goes_on:
        "if shut {\nclose();\n}\nwrite();" gives NONE;
    nothing_where_an_else_follows:
        "if shut {\nreturn;\n} else {\nwrite();\n}\nclose();" gives NONE;
    nothing_where_every_arm_goes_on:
        "match a {\nb => c(),\n_ => d(),\n}\nwrite();" gives NONE;
    a_statement_right_over_the_result:
        "open();\nwrite();\na" gives [3];
    a_statement_right_over_a_returned_result:
        "open();\nwrite();\nreturn a;" gives [3];
    a_statement_right_over_the_remark_on_the_result:
        "open();\nwrite();\n// Saved above.\na" gives [3];
    a_statement_right_over_the_result_of_a_closure:
        "save(|| {\nopen();\nwrite();\na\n});" gives [4];
    nothing_where_an_empty_line_stands_over_the_result:
        "open();\nwrite();\n\na" gives NONE;
    nothing_where_one_statement_stands_over_the_result:
        "write();\na" gives NONE;
    nothing_where_the_body_has_no_result:
        "open();\nwrite();\nclose();" gives NONE;
    nothing_in_a_function_that_declares_no_result:
        "fn close() {\nopen();\nwrite();\nif a {\nb();\n}\n}" gives NONE;
    nothing_where_a_closure_ends_in_a_branch:
        "save(|| {\nopen();\nwrite();\nif a {\nb();\n}\n});" gives NONE;
    nothing_where_the_result_is_that_of_a_block_inside:
        "if a {\nopen();\nwrite();\na\n} else {\nb\n}" gives NONE;
}
