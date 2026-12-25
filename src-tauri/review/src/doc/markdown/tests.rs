use super::{fence_length, inline_code, sanitize_heading_text};

#[test]
fn fence_length_floor_with_no_backticks() {
    assert_eq!(fence_length("hello world\n"), 3);
}

#[test]
fn fence_length_floor_on_empty_body() {
    assert_eq!(fence_length(""), 3);
}

#[test]
fn fence_length_avoids_backtick_collision() {
    assert_eq!(fence_length("foo ``` bar"), 4);
}

#[test]
fn fence_length_handles_four_backtick_run() {
    assert_eq!(fence_length("foo ```` bar"), 5);
}

#[test]
fn fence_length_resets_across_newlines() {
    assert_eq!(fence_length("```\n```"), 4);
}

#[test]
fn fence_length_finds_longest_run_anywhere_in_body() {
    assert_eq!(fence_length("a\nbbb`````ccc\nd"), 6);
}

#[test]
fn inline_code_wraps_a_plain_string() {
    assert_eq!(inline_code("/tmp/repo"), "`/tmp/repo`");
}

#[test]
fn inline_code_escapes_an_embedded_backtick_run() {
    let wrapped = inline_code("weird`path");
    assert!(
        wrapped.starts_with("``") && wrapped.ends_with("``"),
        "a single backtick inside the value needs a 2-backtick delimiter; got: {wrapped}"
    );
    assert!(wrapped.contains("weird`path"));
}

#[test]
fn sanitize_heading_text_replaces_newlines_with_spaces() {
    assert_eq!(sanitize_heading_text("foo\nbar\r\nbaz"), "foo bar  baz");
}
