use crate::doc::instructions::emit_header;
use crate::doc::tests::fixtures::on_nothing;
use crate::doc::{DocThread, RenderInput};
use crate::thread_state::ThreadState;

pub(super) fn header(review: &RenderInput) -> String {
    let mut out = String::new();
    emit_header(&mut out, review);

    out
}

pub(super) fn in_state(state: ThreadState) -> DocThread {
    DocThread {
        state,
        ..on_nothing("a")
    }
}

#[track_caller]
pub(super) fn assert_says(header: &str, part: &str) {
    assert!(header.contains(part), "expected {part:?} in:\n{header}");
}

#[track_caller]
pub(super) fn assert_leaves_out(header: &str, part: &str) {
    assert!(!header.contains(part), "unexpected {part:?} in:\n{header}");
}
