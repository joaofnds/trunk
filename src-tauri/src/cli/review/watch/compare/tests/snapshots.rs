use std::collections::BTreeMap;

use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::reviewdb::reviews::ReviewState;

use crate::cli::review::fixture::{Printed, thread_on};
use crate::cli::review::json;
use crate::cli::review::watch::compare::compare;
use crate::cli::review::watch::snapshot::{ReviewSnap, Snapshot, ThreadSnap};

pub(super) fn assert_ends_an_added_thread(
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

fn review(threads: BTreeMap<ThreadId, ThreadSnap>) -> Snapshot {
    let review = ReviewSnap {
        archived: false,
        title: "Review".to_owned(),
        state: ReviewState::Open,
        threads,
    };

    Snapshot::from([(ReviewId::from("R"), review)])
}
