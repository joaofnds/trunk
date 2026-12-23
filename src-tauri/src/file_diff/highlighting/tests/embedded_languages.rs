use super::shown::{added, highlighted, new_side, syntax_classes};

const CODE: &str = "const total = 1;";

/// The classes of `line`, 400 lines into a file that starts with `opening` and repeats
/// `filler` down to it.
fn classes_far_below(path: &str, opening: &str, filler: &str, line: &str) -> Vec<String> {
    let mut file: Vec<&str> = opening.lines().collect();
    file.resize(399, filler);
    file.push(line);
    let lines = highlighted(path, [vec![added(400, line)]], new_side(&file.join("\n")));

    syntax_classes(&lines[0])
        .into_iter()
        .map(str::to_owned)
        .collect()
}

fn assert_keyword_coloured(path: &str, opening: &str) {
    let classes = classes_far_below(path, opening, CODE, CODE);

    assert!(
        classes.contains(&"syn-keyword".to_owned()),
        "got {classes:?}"
    );
}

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
