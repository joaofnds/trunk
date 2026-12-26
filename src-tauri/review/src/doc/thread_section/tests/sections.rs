use crate::doc::DocThread;
use crate::doc::tests::fixtures::labels;
use crate::doc::thread_section::render_thread_section;

pub(super) fn section(thread: &DocThread) -> String {
    render_thread_section(&labels(), thread)
}

pub(super) fn heading(thread: &DocThread) -> String {
    let section = section(thread);

    section.lines().next().unwrap_or_default().to_string()
}
