//! What changed between two snapshots, as the events that say it.

use super::change::WatchChange;
use super::snapshot::{ReviewSnap, Snapshot, ThreadSnap};
use crate::cli::review::json::PinJson;
use trunk_review::reviewdb::ids::ReviewId;
use trunk_review::reviewdb::replies::Reply;

/// Every change from `old` to `new`, ordered by review id, then threads, then
/// replies. A newly visible review unrolls into its full content, so the watcher
/// gets everything without a fetch.
pub(super) fn compare(old: &Snapshot, new: &Snapshot) -> Vec<WatchChange> {
    let mut changes = Vec::new();

    for (id, review) in new {
        let before = old.get(id).filter(|before| !before.archived);
        match (before, review.archived) {
            (Some(_), true) => changes.push(WatchChange::ReviewArchived { review: id.clone() }),
            (None, true) => {}
            (None, false) => review_added(&mut changes, id, review),
            (Some(before), false) => review_changed(&mut changes, id, before, review),
        }
    }

    for (id, review) in old {
        if !review.archived && !new.contains_key(id) {
            changes.push(WatchChange::ReviewDeleted { review: id.clone() });
        }
    }

    changes
}

fn review_added(changes: &mut Vec<WatchChange>, id: &ReviewId, review: &ReviewSnap) {
    changes.push(WatchChange::ReviewAdded {
        review: id.clone(),
        title: review.title.clone(),
        state: review.state,
    });

    for thread in review.threads.values() {
        thread_added(changes, thread);
    }
}

fn review_changed(
    changes: &mut Vec<WatchChange>,
    id: &ReviewId,
    before: &ReviewSnap,
    after: &ReviewSnap,
) {
    if after.title != before.title {
        changes.push(WatchChange::ReviewRetitled {
            review: id.clone(),
            title: after.title.clone(),
        });
    }

    if after.state != before.state {
        changes.push(WatchChange::ReviewStateChanged {
            review: id.clone(),
            from: before.state,
            to: after.state,
        });
    }

    for (thread_id, thread) in &after.threads {
        match before.threads.get(thread_id) {
            None => thread_added(changes, thread),
            Some(before) => {
                thread_changed(changes, before, thread);
                replies_changed(changes, before, thread);
            }
        }
    }

    for thread_id in before.threads.keys() {
        if !after.threads.contains_key(thread_id) {
            changes.push(WatchChange::ThreadDeleted {
                review: id.clone(),
                thread: thread_id.clone(),
            });
        }
    }
}

fn thread_added(changes: &mut Vec<WatchChange>, added: &ThreadSnap) {
    let thread = &added.thread;
    changes.push(WatchChange::ThreadAdded {
        review: thread.review_id.clone(),
        thread: thread.id.clone(),
        state: thread.state,
        text: thread.text.clone(),
        anchor: thread.target.anchor().cloned(),
        commit_oid: thread.target.noted_commit().map(str::to_owned),
        content_pin: PinJson::of(&thread.target),
        whole_file: thread.target.is_whole_file(),
    });

    changes.extend(
        added
            .replies
            .values()
            .map(|reply| reply_added(added, reply)),
    );
}

fn thread_changed(changes: &mut Vec<WatchChange>, before: &ThreadSnap, after: &ThreadSnap) {
    let (was, is) = (&before.thread, &after.thread);
    let review = || is.review_id.clone();
    let thread = || is.id.clone();

    if is.text != was.text {
        changes.push(WatchChange::ThreadEdited {
            review: review(),
            thread: thread(),
            text: is.text.clone(),
        });
    }

    if is.state != was.state {
        changes.push(WatchChange::ThreadStateChanged {
            review: review(),
            thread: thread(),
            from: was.state,
            to: is.state,
        });
    }

    if let (Some(from), Some(to)) = (was.target.commit(), is.target.commit())
        && from != to
    {
        changes.push(WatchChange::ThreadFollowed {
            review: review(),
            thread: thread(),
            from: from.to_owned(),
            to: to.to_owned(),
            start_line: is.target.anchor().map(|anchor| anchor.lines.start_line),
            end_line: is.target.anchor().map(|anchor| anchor.lines.end_line),
        });
    }

    if is.stale != was.stale {
        changes.push(WatchChange::ThreadStaleChanged {
            review: review(),
            thread: thread(),
            stale: is.stale,
        });
    }
}

fn replies_changed(changes: &mut Vec<WatchChange>, before: &ThreadSnap, after: &ThreadSnap) {
    let thread = &after.thread;
    for (reply_id, reply) in &after.replies {
        match before.replies.get(reply_id) {
            None => changes.push(reply_added(after, reply)),
            Some(was) if was.text != reply.text => changes.push(WatchChange::ReplyEdited {
                review: thread.review_id.clone(),
                thread: thread.id.clone(),
                reply: reply_id.clone(),
                text: reply.text.clone(),
            }),
            Some(_) => {}
        }
    }

    for reply_id in before.replies.keys() {
        if !after.replies.contains_key(reply_id) {
            changes.push(WatchChange::ReplyDeleted {
                review: thread.review_id.clone(),
                thread: thread.id.clone(),
                reply: reply_id.clone(),
            });
        }
    }
}

fn reply_added(on: &ThreadSnap, reply: &Reply) -> WatchChange {
    WatchChange::ReplyAdded {
        review: on.thread.review_id.clone(),
        thread: on.thread.id.clone(),
        reply: reply.id.clone(),
        channel: reply.channel,
        text: reply.text.clone(),
    }
}
