use super::*;
use crate::cli::review::fixture::{
    Printed, a_commit, a_whole_current_file, a_whole_file_of_a_diff, lines_of_a_diff,
    lines_of_the_current_file, nothing, thread_on,
};

fn assert_ends_a_thread_line(Printed { target, json }: Printed) {
    let thread = thread_on(target);

    let printed = line(&ThreadLine::of(&thread.review_id, &thread)).unwrap();

    let expected =
        format!(r#"{{"review":"R","thread":"T","state":"open","stale":false,"text":"why"{json}}}"#);
    assert_eq!(printed, expected + "\n");
}

mod a_line_ends_in_the_place_of_a_comment {
    use super::*;

    #[test]
    fn on_lines_of_a_diff() {
        assert_ends_a_thread_line(lines_of_a_diff());
    }

    #[test]
    fn on_a_whole_file_of_a_diff() {
        assert_ends_a_thread_line(a_whole_file_of_a_diff());
    }

    #[test]
    fn on_a_commit() {
        assert_ends_a_thread_line(a_commit());
    }

    #[test]
    fn on_lines_of_the_current_file() {
        assert_ends_a_thread_line(lines_of_the_current_file());
    }

    #[test]
    fn on_a_whole_current_file() {
        assert_ends_a_thread_line(a_whole_current_file());
    }

    #[test]
    fn on_nothing() {
        assert_ends_a_thread_line(nothing());
    }
}
