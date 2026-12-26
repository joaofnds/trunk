use crate::cli::review::fixture::{Printed, thread_on};
use crate::cli::review::json::{ThreadLine, line};

pub(super) fn assert_ends_a_thread_line(Printed { target, json }: Printed) {
    let thread = thread_on(target);

    let printed = line(&ThreadLine::of(&thread.review_id, &thread)).unwrap();

    let expected =
        format!(r#"{{"review":"R","thread":"T","state":"open","stale":false,"text":"why"{json}}}"#);
    assert_eq!(printed, expected + "\n");
}
