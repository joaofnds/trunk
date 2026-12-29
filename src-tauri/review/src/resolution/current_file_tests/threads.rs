use crate::content_pin::ContentPin;
use crate::reviewdb::ids::ThreadId;
use crate::target::{Scope, Target};
use crate::test_review::run_of;

pub(super) fn a_thread_pinned_to(file_path: &str, block: &str) -> (ThreadId, Target) {
    a_thread_on(file_path, block, Scope::Lines)
}

fn a_thread_on(file_path: &str, block: &str, scope: Scope) -> (ThreadId, Target) {
    let pin = ContentPin {
        file_path: file_path.to_string(),
        block: block.to_string(),
        ordinal: 0,
        span: run_of(1..=1).into(),
    };

    (ThreadId::from("t1"), Target::CurrentFile { pin, scope })
}

pub(super) fn a_thread_about_the_whole_of(file_path: &str, contents: &str) -> (ThreadId, Target) {
    a_thread_on(file_path, contents, Scope::WholeFile)
}
