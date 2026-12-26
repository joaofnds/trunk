mod coloured_lines;

use coloured_lines::{assert_keyword_coloured, classes_far_below};

const CODE: &str = "const total = 1;";

#[test]
fn colours_a_svelte_script_whose_tag_is_above_the_window() {
    assert_keyword_coloured("Panel.svelte", "<script lang=\"ts\">");
}

#[test]
fn colours_a_script_whose_tag_spans_several_lines() {
    assert_keyword_coloured("Panel.vue", "<script\n  setup\n  lang=\"ts\"\n>");
}

#[test]
fn colours_an_html_script() {
    assert_keyword_coloured("index.html", "<!doctype html>\n<html>\n  <script>");
}

#[test]
fn colours_php_opened_at_the_top_of_the_file() {
    let line = "return new Total(1);";

    let classes = classes_far_below("Total.php", "<?php", line, line);

    assert!(
        classes.contains(&"syn-keyword".to_owned()),
        "got {classes:?}"
    );
}

#[test]
fn reads_markup_after_the_script_closed() {
    let opening = "<script>\nconst total = 1;\n</script>";

    let classes = classes_far_below("Panel.svelte", opening, "<hr />", CODE);

    assert_eq!(classes, Vec::<String>::new());
}
