use trunk_review::channel::Channel;
use trunk_review::reviewdb;
use trunk_review::reviewdb::Store;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};
use trunk_review::submission::submit;
use trunk_review::thread_state::ThreadState;

use crate::common::context::TestContext;
use crate::reviewdb::fixtures::comments::submission;
use crate::reviewdb::fixtures::stored::only_review;

/// A review holding one sent thread, driven from `open` to `state` through a
/// real transition (never a direct `UPDATE`).
pub(crate) fn sent_review_with(state: ThreadState) -> (TestContext, Store, ReviewId, ThreadId) {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit(&store, &canonical, submission("please fix"), 1_000).unwrap();
    let id = only_review(&store, &canonical).id;

    let channel = if state == ThreadState::Addressed {
        Channel::Agent
    } else {
        Channel::Human
    };
    if state != ThreadState::Open {
        store
            .write(|tx| {
                reviewdb::threads::set_state(tx, &canonical, &thread_id, state, channel, 1_001)
            })
            .unwrap();
    }

    (ctx, store, id, thread_id)
}
