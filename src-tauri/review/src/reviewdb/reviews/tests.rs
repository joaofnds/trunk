mod sent_threads;

use crate::delivery::Delivery;
use crate::thread_state::ThreadState;
use sent_threads::{a_sent_thread_counts_until_it_settles, waits_on_someone};

a_sent_thread_counts_until_it_settles! {
    an_open_thread: ThreadState::Open;
    an_addressed_thread: ThreadState::Addressed;
    a_done_thread: ThreadState::Done;
    a_dismissed_thread: ThreadState::Dismissed;
}
