use crate::channel::Channel;
use crate::thread_state::ThreadState;

pub(super) fn offered(from: ThreadState, by: Channel) -> Vec<ThreadState> {
    from.allowed_transitions(by)
}
