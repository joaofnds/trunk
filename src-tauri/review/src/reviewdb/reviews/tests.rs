use super::*;
use crate::delivery::Delivery;
use crate::reviewdb::threads;
use crate::target::Target;
use crate::thread_state::ThreadState;
use tempfile::TempDir;

/// Whether a review with one thread, delivered so and in `state`, still waits on someone.
fn waits_on_someone(delivery: Delivery, state: ThreadState) -> bool {
    let dir = TempDir::new().unwrap();
    let store = super::super::open(dir.path()).unwrap();
    let repo = Path::new("/repo");
    let review = store
        .write(|tx| {
            let id = ensure_active(tx, repo, 0)?;
            let thread = threads::insert(
                tx,
                &id,
                threads::NewThread {
                    text: "text".into(),
                    target: Target::None,
                    cached_excerpt: None,
                    delivery,
                },
                0,
            )?;
            tx.run(
                "UPDATE threads SET state = ?2 WHERE id = ?1",
                rusqlite::params![&thread, state],
            )?;
            Ok(get(tx, &id)?.expect("the review was just made"))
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

a_sent_thread_counts_until_it_settles! {
    an_open_thread: ThreadState::Open;
    an_addressed_thread: ThreadState::Addressed;
    a_done_thread: ThreadState::Done;
    a_dismissed_thread: ThreadState::Dismissed;
}
