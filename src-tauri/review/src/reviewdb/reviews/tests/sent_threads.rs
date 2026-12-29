use std::path::Path;

use tempfile::TempDir;

use crate::delivery::Delivery;
use crate::reviewdb::reviews::active::ensure_active;
use crate::reviewdb::reviews::{ReviewState, get};
use crate::reviewdb::statements::Statements;
use crate::reviewdb::threads;
use crate::test_review::Comment;
use crate::thread_state::ThreadState;

pub(super) fn waits_on_someone(delivery: Delivery, state: ThreadState) -> bool {
    let dir = TempDir::new().unwrap();
    let store = crate::reviewdb::open(dir.path()).unwrap();
    let repo = Path::new("/repo");
    let review = store
        .write(|transaction| {
            let id = ensure_active(transaction, repo, 0)?;
            let comment = Comment::saying("text").sent_as(delivery);
            let thread = threads::insert(transaction, &id, comment.into(), 0)?;
            transaction.run(
                "UPDATE threads SET state = ?2 WHERE id = ?1",
                rusqlite::params![&thread, state],
            )?;

            Ok(get(transaction, &id)?.expect("the review was just made"))
        })
        .unwrap();

    assert_eq!(
        review.unresolved_count > 0,
        review.state == ReviewState::Open
    );

    review.state == ReviewState::Open
}

macro_rules! a_sent_thread_counts_until_it_settles {
    ($($name:ident: $state:expr;)*) => {$(
        mod $name {
            use super::*;

            #[test]
            fn sent() {
                assert_eq!(
                    waits_on_someone(Delivery::Send, $state),
                    !$state.is_settled()
                );
            }

            #[test]
            fn held() {
                assert!(!waits_on_someone(Delivery::Hold, $state));
            }
        }
    )*};
}

pub(super) use a_sent_thread_counts_until_it_settles;
