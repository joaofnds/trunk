mod snapshots;

use crate::cli::review::fixture::{
    a_commit, a_whole_current_file, a_whole_file_of_a_diff, lines_of_a_diff,
    lines_of_the_current_file, nothing,
};
use snapshots::assert_ends_an_added_thread;

mod an_added_thread_ends_in_the_place_of_its_comment {
    use super::*;

    #[test]
    fn on_lines_of_a_diff() {
        assert_ends_an_added_thread(lines_of_a_diff());
    }

    #[test]
    fn on_a_whole_file_of_a_diff() {
        assert_ends_an_added_thread(a_whole_file_of_a_diff());
    }

    #[test]
    fn on_a_commit() {
        assert_ends_an_added_thread(a_commit());
    }

    #[test]
    fn on_lines_of_the_current_file() {
        assert_ends_an_added_thread(lines_of_the_current_file());
    }

    #[test]
    fn on_a_whole_current_file() {
        assert_ends_an_added_thread(a_whole_current_file());
    }

    #[test]
    fn on_nothing() {
        assert_ends_an_added_thread(nothing());
    }
}
