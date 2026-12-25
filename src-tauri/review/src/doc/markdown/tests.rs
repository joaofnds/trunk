use super::{confined, fence_length, inline_code, sanitize_heading_text};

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

mod confined_text {
    use super::*;

    #[test]
    fn escapes_a_line_that_would_open_a_heading() {
        assert_eq!(confined("a\n   ## b\n"), "a\n   \\## b\n");
    }

    #[test]
    fn keeps_a_hash_inside_a_code_fence() {
        let code = "```sh\n# install\nmake\n```\n";

        assert_eq!(confined(code), code);
    }

    #[test]
    fn keeps_a_hash_inside_a_fence_that_a_list_item_indents() {
        let listed = "1. run\n   ~~~\n   # install\n   ~~~\n";

        assert_eq!(confined(listed), listed);
    }

    #[test]
    fn escapes_a_hash_left_of_an_indented_fence() {
        assert_eq!(
            confined("- a\n  ```\n# b\n  ```"),
            "- a\n  ```\n\\# b\n  ```"
        );
    }

    #[test]
    fn escapes_a_hash_after_the_fence_closes() {
        assert_eq!(confined("```\na\n```\n# b"), "```\na\n```\n\\# b");
    }

    #[test]
    fn takes_a_shorter_run_of_backticks_for_code_inside_a_longer_fence() {
        let nested = "````\n```\n# a\n````";

        assert_eq!(confined(nested), nested);
    }

    #[test]
    fn takes_code_on_one_line_for_no_fence() {
        assert_eq!(confined("```a``` b\n# c"), "```a``` b\n\\# c");
    }

    #[test]
    fn closes_a_fence_left_open() {
        assert_eq!(confined("~~~~\na"), "~~~~\na\n~~~~\n");
    }
}
