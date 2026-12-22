use super::*;
use crate::machines::connection::fixture::Written;

#[test]
fn a_beat_is_written_each_time_one_falls_due() {
    let written = Written::default();
    let link = Mutex::new(Link::over(written.clone()));

    keep_alive(&link, std::iter::repeat_n((), 2));

    assert_eq!(written.text(), "{\"beat\":1}\n{\"beat\":1}\n");
}

#[test]
fn no_beat_falls_due_once_the_connection_has_ended_however_far_off_the_next_was() {
    let (open, closed) = mpsc::channel();
    let mut due = every(Duration::MAX, closed);

    drop(open);

    assert_eq!(due.next(), None);
}
