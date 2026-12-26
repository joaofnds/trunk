use crate::reviewdb::ids::ThreadId;
use crate::test_review::ReviewRepo;
use crate::thread_state::ThreadState;

pub(crate) fn a_sent_thread(state: ThreadState) -> (ReviewRepo, ThreadId) {
    let repo = ReviewRepo::empty();
    let thread = repo.comment("please fix");
    if state != ThreadState::Open {
        repo.mark(&thread, state, 1_001);
    }

    (repo, thread)
}
