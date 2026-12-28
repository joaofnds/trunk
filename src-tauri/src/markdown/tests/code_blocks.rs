mod code_lines;

use super::fixtures::{
    ChangedBlock, assert_has, assert_lacks, changed, diff_md_ignoring_whitespace, marked_text,
};
use super::legibility::marks;
use code_lines::{code_lines, fenced, long_code};

#[test]
fn a_changed_line_stands_as_it_was_above_how_it_is_in_the_merged_copy() {
    let code = changed(
        &fenced(&["let a = 1;", "let b = 2;", "let c = 3;"]),
        &fenced(&["let a = 1;", "let b = 20;", "let c = 3;"]),
    );

    assert_eq!(
        code_lines(code.merged_copy()),
        ["let a = 1;", "-let b = 2;", "+let b = 20;", "let c = 3;"]
    );
}

#[test]
fn the_lines_removed_together_stand_above_the_ones_added_together() {
    let code = changed(
        &fenced(&["let a = 1;", "let b = 2;"]),
        &fenced(&["let a = 10;", "let b = 20;"]),
    );

    assert_eq!(
        code_lines(code.merged_copy()),
        ["-let a = 1;", "-let b = 2;", "+let a = 10;", "+let b = 20;"]
    );
}

#[test]
fn a_removed_line_stands_where_it_was() {
    let code = changed(
        &fenced(&["let a = 1;", "let b = 2;", "let c = 3;"]),
        &fenced(&["let a = 1;", "let c = 3;"]),
    );

    assert_eq!(
        code_lines(code.merged_copy()),
        ["let a = 1;", "-let b = 2;", "let c = 3;"]
    );
    assert_eq!(code_lines(&code.after), ["let a = 1;", "let c = 3;"]);
}

#[test]
fn each_split_column_tints_its_own_side_of_the_change() {
    let code = changed(
        &fenced(&["let a = 1;", "let b = 2;"]),
        &fenced(&["let a = 1;", "let b = 20;"]),
    );

    assert_eq!(code_lines(&code.before), ["let a = 1;", "-let b = 2;"]);
    assert_eq!(code_lines(&code.after), ["let a = 1;", "+let b = 20;"]);
    assert!(code.has_tints);
}

#[test]
fn a_changed_line_marks_the_words_that_changed() {
    let code = changed(
        "```\nretry after one minute\n```",
        "```\nretry after two minutes\n```",
    );

    assert_eq!(marked_text(&code.before), ["one minute"]);
    assert_eq!(marked_text(&code.after), ["two minutes"]);
}

#[test]
fn a_changed_line_keeps_its_colors() {
    let code = changed(&fenced(&["let a = 1;"]), &fenced(&["let a = 20;"]));

    assert_has(&code.after, r#"<span class="syn-keyword">let</span>"#);
    assert_has(
        &code.after,
        r#"<ins class="md-word-add"><span class="syn-number">20</span></ins>"#,
    );
}

#[test]
fn a_changed_line_is_colored_by_the_lines_above_it() {
    let code = changed(
        &fenced(&["/* note", "let a = 1;", "*/"]),
        &fenced(&["/* note", "let a = 2;", "*/"]),
    );

    assert_lacks(&code.after, "syn-keyword");
    assert_has(&code.after, "syn-comment");
}

#[test]
fn an_element_named_in_the_code_stays_text() {
    let code = changed("```\n<b>one</b>\n```", "```\n<b>two</b>\n```");

    assert_has(&code.after, "&lt;b&gt;");
}

#[test]
fn an_indented_block_is_compared_line_by_line() {
    let code = changed("    one\n    two\n", "    one\n    three\n");

    assert_eq!(code_lines(code.merged_copy()), ["one", "-two", "+three"]);
}

mod whitespace {
    use super::*;

    #[test]
    fn is_a_change_when_it_counts() {
        let code = changed(&fenced(&["a();", "b();"]), &fenced(&["a();", "    b();"]));

        assert_eq!(code_lines(code.merged_copy()), ["a();", "-b();", "+b();"]);
        assert!(!code.renders_identically);
    }

    #[test]
    fn is_no_change_when_it_is_ignored() {
        let diff = diff_md_ignoring_whitespace(
            &fenced(&["a();", "b();", "c();"]),
            &fenced(&["a();", "    b();", "d();"]),
        );

        let code = ChangedBlock::only_one_in(&diff.rows);
        assert_eq!(
            code_lines(code.merged_copy()),
            ["a();", "b();", "-c();", "+d();"]
        );
    }
}

#[test]
fn a_blank_line_dropped_from_the_end_changes_no_other_when_whitespace_is_ignored() {
    let diff =
        diff_md_ignoring_whitespace(&fenced(&["a();", "b();", ""]), &fenced(&["c();", "b();"]));

    let code = ChangedBlock::only_one_in(&diff.rows);
    assert_eq!(code_lines(&code.after), ["+c();", "b();"]);
}

mod a_long_block {
    use super::*;

    #[test]
    fn folds_to_the_changed_line_and_the_lines_of_context_around_it() {
        let code = changed(&long_code("old"), &long_code("new"));

        let folded = code_lines(code.folded_copy());
        assert_eq!(folded.first().unwrap(), "[7 lines hidden]");
        assert_eq!(folded[1..4], ["line 7", "line 8", "line 9"]);
        assert_eq!(folded[4..6], ["-line 10 old", "+line 10 new"]);
        assert_eq!(folded.last().unwrap(), "[6 lines hidden]");
    }

    #[test]
    fn folds_each_split_column() {
        let code = changed(&long_code("old"), &long_code("new"));

        let before = code_lines(&code.folded_before.unwrap());
        let after = code_lines(&code.folded_after.unwrap());
        assert_eq!(before[4], "-line 10 old");
        assert_eq!(after[4], "+line 10 new");
        assert_eq!(before.len(), after.len());
    }

    #[test]
    fn keeps_the_lines_a_new_one_landed_between_in_the_before_column() {
        let before = long_code("here");
        let after = before.replace("line 10 here", "line 10 here\nbrand new");

        let code = changed(&before, &after);

        let before = code_lines(&code.folded_before.unwrap());
        assert!(before.contains(&"line 10 here".to_string()), "{before:?}");
        assert!(before.contains(&"line 11".to_string()), "{before:?}");
    }

    #[test]
    fn folds_nothing_when_every_line_is_within_the_context() {
        let code = changed(&fenced(&["a();", "b();"]), &fenced(&["a();", "c();"]));

        assert_eq!(code.folded, None);
    }
}

#[test]
fn a_block_whose_language_alone_changed_keeps_the_wash() {
    let code = changed("```rust\nlet a = 1;\n```", "```js\nlet a = 1;\n```");

    assert_eq!(code.merged, None);
    assert_eq!(marks(&code.before) + marks(&code.after), 0);
}
