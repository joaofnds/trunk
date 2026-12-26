use std::collections::BTreeMap;

use trunk_review::reviewdb::ids::ThreadId;
use trunk_review::reviewdb::reviews::ReviewState;

use super::*;
use crate::cli::review::fixture::{
    Printed, a_commit, a_whole_current_file, a_whole_file_of_a_diff, lines_of_a_diff,
    lines_of_the_current_file, nothing, thread_on,
};
use crate::cli::review::json;

fn review(threads: BTreeMap<ThreadId, ThreadSnap>) -> Snapshot {
    let review = ReviewSnap {
        archived: false,
        title: "Review".to_owned(),
        state: ReviewState::Open,
        threads,
    };

    Snapshot::from([(ReviewId::from("R"), review)])
}

fn assert_ends_an_added_thread(
    Printed {
        target,
        json: place,
    }: Printed,
) {
    let thread = thread_on(target);
    let added = ThreadSnap {
        thread,
        replies: BTreeMap::new(),
    };
    let threads = BTreeMap::from([(added.thread.id.clone(), added)]);

    let changes = compare(&review(BTreeMap::new()), &review(threads));

    let printed: String = changes
        .iter()
        .map(|change| json::line(change).unwrap())
        .collect();
    let expected = format!(
        r#"{{"event":"thread_added","review":"R","thread":"T","state":"open","text":"why"{place}}}"#
    );
    assert_eq!(printed, expected + "\n");
}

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
