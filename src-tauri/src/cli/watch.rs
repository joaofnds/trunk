//! The `watch` verb: blocks on the store's doorbell (`reviewdb::events`) and
//! streams changes to the reviews visible to the agent through the caller's sink.

use std::io::Write;
use trunk_git::error::TrunkError;
use trunk_review::reviewdb;

/// Block on the store's doorbell and stream changes to the reviews visible to the agent.
///
/// Plain mode writes one review id per changed review; `--json` writes one
/// self-contained NDJSON event per change with its full data, so a harness
/// never refetches or rediffs. Both modes read off the same entity diff.
/// Unsent reviews never enter the snapshot, so their edits wake the
/// process and write nothing. Output is unbounded, unlike the other verbs.
///
/// # Errors
///
/// Returns `store_newer` when a newer Trunk has migrated the store, and
/// whatever reading a snapshot off the store returns.
#[cfg(unix)]
pub fn watch(
    store: &reviewdb::Store,
    canonical: &std::path::Path,
    json: bool,
    out: &mut dyn Write,
) -> Result<(), TrunkError> {
    // Subscribe before the baseline: a commit before the baseline is already
    // inside it, one after leaves a queued ring — no ordering loses a change.
    let events = reviewdb::events::subscribe(store.data_dir())?;
    let mut seen = agent_snapshot(store, canonical)?;

    // The readiness line: a harness (and the tests) must know the doorbell
    // is bound before mutating, or the change precedes the watch.
    writeln!(out, "# watching {}", canonical.display()).ok();
    out.flush().ok();

    while let Some(event) = events.recv() {
        match event {
            reviewdb::events::StoreEvent::Refused => {
                return Err(TrunkError::new(
                    "store_newer",
                    "the store was migrated by a newer Trunk, so restart this watch with that binary",
                ));
            }
            reviewdb::events::StoreEvent::Changed { .. } => {
                let current = agent_snapshot(store, canonical)?;
                let changes = diff_snapshots(&seen, &current);

                if json {
                    for change in &changes {
                        writeln!(
                            out,
                            "{}",
                            serde_json::to_string(change)
                                .map_err(|e| TrunkError::new("json", e.to_string()))?
                        )
                        .ok();
                    }
                } else {
                    let mut reviews_changed: Vec<&str> =
                        changes.iter().map(WatchChange::review).collect();
                    reviews_changed.dedup();
                    for id in reviews_changed {
                        writeln!(out, "{id}").ok();
                    }
                }
                out.flush().ok();
                seen = current;
            }
        }
    }

    Ok(())
}

/// # Errors
///
/// Always returns `unsupported`: `watch` is unix-only today.
#[cfg(not(unix))]
pub fn watch(
    _store: &reviewdb::Store,
    _canonical: &std::path::Path,
    _json: bool,
    _out: &mut dyn Write,
) -> Result<(), TrunkError> {
    Err(TrunkError::new(
        "unsupported",
        "watch is not supported on this platform yet",
    ))
}

#[cfg(unix)]
mod watch_feed {
    //! The watch verb's view of the store and its wire events. The snapshot
    //! holds everything the events may need to say, so a diff is
    //! self-contained; `BTreeMap` keys make event order deterministic.

    use serde::Serialize;
    use std::collections::BTreeMap;
    use trunk_review::reviewdb::reviews::ReviewState;
    use trunk_review::types::{Anchor, ContentPin};
    use trunk_review::types::{Channel, ThreadState};

    pub type Snapshot = BTreeMap<String, ReviewSnap>;

    pub struct ReviewSnap {
        /// An archived review is kept as a bare marker with no content, so
        /// its leaving reads as archived rather than deleted.
        pub archived: bool,
        pub title: String,
        pub state: ReviewState,
        pub threads: BTreeMap<String, ThreadSnap>,
    }

    pub struct ThreadSnap {
        pub state: ThreadState,
        pub stale: bool,
        pub text: String,
        pub anchor: Option<Anchor>,
        pub commit_oid: Option<String>,
        pub content_pin: Option<ContentPin>,
        pub whole_file: bool,
        pub replies: BTreeMap<String, ReplySnap>,
    }

    pub struct ReplySnap {
        pub channel: Channel,
        pub text: String,
    }

    /// One NDJSON line of `watch --json`. Additive evolution: fields and
    /// variants may appear and existing ones keep their meaning, save the one
    /// break `docs/review-cli.md` records for the review lifecycle.
    #[derive(Serialize)]
    #[serde(tag = "event", rename_all = "snake_case")]
    pub enum WatchChange {
        ReviewAdded {
            review: String,
            title: String,
            state: ReviewState,
        },
        ReviewRetitled {
            review: String,
            title: String,
        },
        ReviewStateChanged {
            review: String,
            from: ReviewState,
            to: ReviewState,
        },
        ReviewDeleted {
            review: String,
        },
        ReviewArchived {
            review: String,
        },
        ThreadAdded {
            review: String,
            thread: String,
            state: ThreadState,
            text: String,
            #[serde(skip_serializing_if = "Option::is_none")]
            anchor: Option<Anchor>,
            #[serde(skip_serializing_if = "Option::is_none")]
            commit_oid: Option<String>,
            #[serde(skip_serializing_if = "Option::is_none")]
            content_pin: Option<crate::cli::render::PinJson>,
            #[serde(skip_serializing_if = "std::ops::Not::not")]
            whole_file: bool,
        },
        ThreadEdited {
            review: String,
            thread: String,
            text: String,
        },
        ThreadStateChanged {
            review: String,
            thread: String,
            from: ThreadState,
            to: ThreadState,
        },
        ThreadStaleChanged {
            review: String,
            thread: String,
            stale: bool,
        },
        /// The thread's commit was rewritten and the thread moved to the copy,
        /// at the lines its code now sits on when it has lines.
        ThreadFollowed {
            review: String,
            thread: String,
            from: String,
            to: String,
            #[serde(skip_serializing_if = "Option::is_none")]
            start_line: Option<u32>,
            #[serde(skip_serializing_if = "Option::is_none")]
            end_line: Option<u32>,
        },
        ThreadDeleted {
            review: String,
            thread: String,
        },
        ReplyAdded {
            review: String,
            thread: String,
            reply: String,
            channel: Channel,
            text: String,
        },
        ReplyEdited {
            review: String,
            thread: String,
            reply: String,
            text: String,
        },
        ReplyDeleted {
            review: String,
            thread: String,
            reply: String,
        },
    }

    impl WatchChange {
        pub fn review(&self) -> &str {
            match self {
                Self::ReviewAdded { review, .. }
                | Self::ReviewRetitled { review, .. }
                | Self::ReviewStateChanged { review, .. }
                | Self::ReviewDeleted { review }
                | Self::ReviewArchived { review }
                | Self::ThreadAdded { review, .. }
                | Self::ThreadEdited { review, .. }
                | Self::ThreadStateChanged { review, .. }
                | Self::ThreadStaleChanged { review, .. }
                | Self::ThreadFollowed { review, .. }
                | Self::ThreadDeleted { review, .. }
                | Self::ReplyAdded { review, .. }
                | Self::ReplyEdited { review, .. }
                | Self::ReplyDeleted { review, .. } => review,
            }
        }
    }
}

#[cfg(unix)]
use watch_feed::{ReplySnap, ReviewSnap, Snapshot, ThreadSnap, WatchChange};

/// Everything the events may need to say about the reviews the agent was sent
/// in this repo. Unsent reviews are excluded, which is the no-leak rule again,
/// and an archived one leaves only a marker.
#[cfg(unix)]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn agent_snapshot(
    store: &reviewdb::Store,
    canonical: &std::path::Path,
) -> Result<Snapshot, TrunkError> {
    store.read(|conn| {
        let mut snapshot = Snapshot::new();
        for review in trunk_review::reviewdb::reviews::list(conn, canonical)? {
            if review.sent_thread_count == 0 {
                continue;
            }
            if review.archived {
                snapshot.insert(
                    review.id,
                    ReviewSnap {
                        archived: true,
                        title: review.title,
                        state: review.state,
                        threads: std::collections::BTreeMap::new(),
                    },
                );
                continue;
            }

            let mut threads = std::collections::BTreeMap::new();
            for (thread, replies) in trunk_review::reviewdb::threads::list_with_replies(
                conn,
                &review.id,
                trunk_review::types::Channel::Agent,
            )? {
                threads.insert(
                    thread.id,
                    ThreadSnap {
                        state: thread.state,
                        stale: thread.stale,
                        text: thread.text,
                        anchor: thread.anchor,
                        commit_oid: thread.commit_oid,
                        content_pin: thread.content_pin,
                        whole_file: thread.whole_file,
                        replies: replies
                            .into_iter()
                            .map(|r| {
                                (
                                    r.id,
                                    ReplySnap {
                                        channel: r.channel,
                                        text: r.text,
                                    },
                                )
                            })
                            .collect(),
                    },
                );
            }

            snapshot.insert(
                review.id,
                ReviewSnap {
                    archived: false,
                    title: review.title,
                    state: review.state,
                    threads,
                },
            );
        }
        Ok(snapshot)
    })
}

/// Entity-level diff, ordered by review id, then threads, then replies. A
/// newly visible review unrolls into its full content, so the watcher gets
/// everything without a fetch.
#[cfg(unix)]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn diff_snapshots(old: &Snapshot, new: &Snapshot) -> Vec<WatchChange> {
    let mut changes = Vec::new();

    for (id, review) in new {
        let before = old.get(id).filter(|before| !before.archived);
        if review.archived {
            if before.is_some() {
                changes.push(WatchChange::ReviewArchived { review: id.clone() });
            }
            continue;
        }
        match before {
            None => {
                changes.push(WatchChange::ReviewAdded {
                    review: id.clone(),
                    title: review.title.clone(),
                    state: review.state,
                });
                for (thread_id, thread) in &review.threads {
                    push_thread_added(&mut changes, id, thread_id, thread);
                }
            }
            Some(before) => {
                if review.title != before.title {
                    changes.push(WatchChange::ReviewRetitled {
                        review: id.clone(),
                        title: review.title.clone(),
                    });
                }
                if review.state != before.state {
                    changes.push(WatchChange::ReviewStateChanged {
                        review: id.clone(),
                        from: before.state,
                        to: review.state,
                    });
                }
                for (thread_id, thread) in &review.threads {
                    match before.threads.get(thread_id) {
                        None => push_thread_added(&mut changes, id, thread_id, thread),
                        Some(t) => diff_thread(&mut changes, id, thread_id, t, thread),
                    }
                }
                for thread_id in before.threads.keys() {
                    if !review.threads.contains_key(thread_id) {
                        changes.push(WatchChange::ThreadDeleted {
                            review: id.clone(),
                            thread: thread_id.clone(),
                        });
                    }
                }
            }
        }
    }

    for (id, review) in old {
        if !review.archived && !new.contains_key(id) {
            changes.push(WatchChange::ReviewDeleted { review: id.clone() });
        }
    }

    changes
}

#[cfg(unix)]
fn push_thread_added(
    changes: &mut Vec<WatchChange>,
    review: &str,
    thread_id: &str,
    thread: &ThreadSnap,
) {
    changes.push(WatchChange::ThreadAdded {
        review: review.to_string(),
        thread: thread_id.to_string(),
        state: thread.state,
        text: thread.text.clone(),
        anchor: thread.anchor.clone(),
        commit_oid: thread.commit_oid.clone(),
        content_pin: super::render::pin_json(thread.content_pin.as_ref(), thread.whole_file),
        whole_file: thread.whole_file,
    });
    for (reply_id, reply) in &thread.replies {
        changes.push(WatchChange::ReplyAdded {
            review: review.to_string(),
            thread: thread_id.to_string(),
            reply: reply_id.clone(),
            channel: reply.channel,
            text: reply.text.clone(),
        });
    }
}

#[cfg(unix)]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn diff_thread(
    changes: &mut Vec<WatchChange>,
    review: &str,
    thread_id: &str,
    before: &ThreadSnap,
    after: &ThreadSnap,
) {
    if after.text != before.text {
        changes.push(WatchChange::ThreadEdited {
            review: review.to_string(),
            thread: thread_id.to_string(),
            text: after.text.clone(),
        });
    }
    if after.state != before.state {
        changes.push(WatchChange::ThreadStateChanged {
            review: review.to_string(),
            thread: thread_id.to_string(),
            from: before.state,
            to: after.state,
        });
    }
    if let (Some(from), Some(to)) = (located_on(before), located_on(after))
        && from != to
    {
        changes.push(WatchChange::ThreadFollowed {
            review: review.to_string(),
            thread: thread_id.to_string(),
            from: from.to_string(),
            to: to.to_string(),
            start_line: after.anchor.as_ref().map(|anchor| anchor.start_line),
            end_line: after.anchor.as_ref().map(|anchor| anchor.end_line),
        });
    }
    if after.stale != before.stale {
        changes.push(WatchChange::ThreadStaleChanged {
            review: review.to_string(),
            thread: thread_id.to_string(),
            stale: after.stale,
        });
    }

    for (reply_id, reply) in &after.replies {
        match before.replies.get(reply_id) {
            None => changes.push(WatchChange::ReplyAdded {
                review: review.to_string(),
                thread: thread_id.to_string(),
                reply: reply_id.clone(),
                channel: reply.channel,
                text: reply.text.clone(),
            }),
            Some(r) if r.text != reply.text => changes.push(WatchChange::ReplyEdited {
                review: review.to_string(),
                thread: thread_id.to_string(),
                reply: reply_id.clone(),
                text: reply.text.clone(),
            }),
            Some(_) => {}
        }
    }
    for reply_id in before.replies.keys() {
        if !after.replies.contains_key(reply_id) {
            changes.push(WatchChange::ReplyDeleted {
                review: review.to_string(),
                thread: thread_id.to_string(),
                reply: reply_id.clone(),
            });
        }
    }
}

/// The commit a thread sits on: its anchor's, or a commit note's own.
#[cfg(unix)]
fn located_on(thread: &ThreadSnap) -> Option<&str> {
    thread
        .anchor
        .as_ref()
        .map(|anchor| anchor.commit_oid.as_str())
        .or(thread.commit_oid.as_deref())
}

#[cfg(all(test, unix))]
mod tests {
    use super::WatchChange;
    use std::path::Path;
    use trunk_review::reviewdb::reviews::ReviewState;
    use trunk_review::types::{Channel, ThreadState};

    fn event_name(change: &WatchChange) -> String {
        let line = serde_json::to_value(change).unwrap();
        line["event"].as_str().unwrap().to_string()
    }

    #[test]
    fn the_agent_guide_names_every_event_it_tells_the_agent_to_answer_by_its_wire_name() {
        let (review, thread, reply) = ("R".to_string(), "T".to_string(), "P".to_string());
        let named = [
            WatchChange::ReviewAdded {
                review: review.clone(),
                title: String::new(),
                state: ReviewState::Open,
            },
            WatchChange::ThreadAdded {
                review: review.clone(),
                thread: thread.clone(),
                state: ThreadState::Open,
                text: String::new(),
                anchor: None,
                commit_oid: None,
                content_pin: None,
                whole_file: false,
            },
            WatchChange::ThreadEdited {
                review: review.clone(),
                thread: thread.clone(),
                text: String::new(),
            },
            WatchChange::ThreadStateChanged {
                review: review.clone(),
                thread: thread.clone(),
                from: ThreadState::Addressed,
                to: ThreadState::Open,
            },
            WatchChange::ReplyAdded {
                review: review.clone(),
                thread: thread.clone(),
                reply: reply.clone(),
                channel: Channel::Human,
                text: String::new(),
            },
            WatchChange::ReplyEdited {
                review,
                thread,
                reply,
                text: String::new(),
            },
        ];

        let guide = trunk_review::guide::render(Path::new("/bin/trunk"));

        for change in &named {
            let event = event_name(change);
            assert!(
                guide.contains(&format!("`{event}`")),
                "the guide does not name `{event}`, so an agent following it never answers that event"
            );
        }
    }
}
