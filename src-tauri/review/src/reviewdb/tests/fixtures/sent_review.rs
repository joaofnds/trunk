use crate::channel::Channel;
use crate::reviewdb;
use crate::reviewdb::Store;
use crate::reviewdb::ids::{ReviewId, ThreadId};
use crate::submission::submit;
use crate::thread_state::ThreadState;

use crate::reviewdb::tests::fixtures::comments::submission;
use crate::reviewdb::tests::fixtures::stored::only_review;
use crate::test_context::TestContext;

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
