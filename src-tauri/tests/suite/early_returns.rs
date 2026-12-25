mod crowded;

use crowded::{crowded_in, crowded_in_the_workspace};

#[test]
fn an_empty_line_follows_every_early_return() {
    let crowded = crowded_in_the_workspace();

    assert!(
        crowded.is_empty(),
        "put an empty line after each of these, which end by leaving: {crowded:#?}"
    );
}

macro_rules! finds {
    ($($name:ident: $body:literal gives $lines:expr;)*) => {$(
        #[test]
        fn $name() {
            let source = format!("fn save() {{\n{}\n}}", $body);

            assert_eq!(crowded_in(&source), $lines);
        }
    )*};
}

const NONE: [usize; 0] = [];

finds! {
    a_return_with_code_right_under_it:
        "if shut {\nreturn;\n}\nwrite();" gives [4];
    a_skipped_turn_of_a_loop:
        "for a in b {\nif shut {\ncontinue;\n}\nwrite();\n}" gives [5];
    a_value_or_leave:
        "let Some(a) = b else {\nreturn;\n};\nwrite();" gives [4];
    a_block_that_ends_by_leaving:
        "if shut {\nclose();\nbreak;\n}\nwrite();" gives [5];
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
}
