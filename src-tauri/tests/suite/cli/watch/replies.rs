use crate::cli::fixtures::reviewed::Reviewed;
use crate::cli::fixtures::watch_child::WatchChild;

/// A line that should not have been printed lands before the line of the first reply, or
/// with it and so before the line of the second. Each is read before the next is written,
/// since the watch compares two writes at once when they come close together.
pub(super) fn assert_two_replies_come_next(repo: &Reviewed, watch: &WatchChild) {
    let replies = ["a visible reply", "and another"];

    let printed = replies.map(|text| {
        repo.printed_by(&["reply", repo.note.as_str(), text]);
        watch.next_event()["text"].clone()
    });

    assert_eq!(printed, replies);
}
