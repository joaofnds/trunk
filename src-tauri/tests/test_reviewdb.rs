//! The persistent review store, driven through the command layer's `_inner`
//! seams — the same wedge `test_review.rs` uses for the JSON session store.

mod common;

use common::context::TestContext;
use common::repository_manifest::repository_manifest;
use trunk_git::environment::Environment;
use trunk_git::error::Code;
use trunk_lib::commands::review::{
    SubmitThreadRequest, list_threads_inner, set_active_review_inner, set_thread_state_inner,
    submit_thread_inner,
};
use trunk_review::types::{Anchor, Side, Source};
use trunk_review::types::{Channel, Delivery, ThreadState};

/// A sweep clock past every test's mint time plus the in-flight grace window,
/// so a test that wants the grace window's protection asks for it explicitly.
const SWEEP_NOW: i64 = 10_000 + trunk_review::reviewdb::pins::IN_FLIGHT_GRACE_SECS;
use trunk_review::reviewdb::{self, reviews::ReviewState};

/// A commit-set member with the subject a test stores it under.
fn member(oid: &str, subject: &str) -> reviewdb::commits::ReviewCommit {
    reviewdb::commits::ReviewCommit {
        oid: oid.to_string(),
        subject: subject.to_string(),
    }
}

fn diff_anchor() -> Anchor {
    Anchor {
        commit_oid: "abc123def456".to_string(),
        file_path: "src/lib/foo.rs".to_string(),
        source: Source::Diff,
        side: Side::New,
        start_line: 12,
        end_line: 34,
    }
}

fn submission(text: &str) -> SubmitThreadRequest {
    SubmitThreadRequest {
        whole_file: false,
        text: text.to_string(),
        anchor: Some(diff_anchor()),
        commit_oid: None,
        content_pin: None,
        cached_excerpt: Some("let x = 1;".to_string()),
        clears_draft: true,
        delivery: Delivery::Send,
    }
}

fn held(text: &str) -> SubmitThreadRequest {
    SubmitThreadRequest {
        delivery: Delivery::Hold,
        ..submission(text)
    }
}

/// The v1 `threads` CHECK lists the anchor kinds v1 knew, and a migrated store
/// still carries that constraint, so widening it needs the table rebuilt.
#[test]
fn a_migrated_store_accepts_the_current_file_anchor_kind() {
    let ctx = TestContext::new_empty();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let kinds: String = store
        .read(|conn| {
            conn.query_row(
                "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'threads'",
                [],
                |row| row.get(0),
            )
            .map_err(|e| trunk_git::error::TrunkError::new(Code::Store, e.to_string()))
        })
        .unwrap();

    assert!(
        kinds.contains("current_file"),
        "the anchor_kind CHECK must admit a current-file thread, or every insert is refused",
    );
}

/// Rebuilding `threads` means dropping it, and `replies` cascades from it. With
/// foreign keys left on for the rebuild every reply in the store is deleted on
/// the way to a schema change that was supposed to add columns.
#[test]
fn the_v8_rebuild_keeps_the_replies_hanging_off_a_thread() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();

    let thread_id = {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        let id = submit_thread_inner(&store, &canonical, submission("root"), 1_000).unwrap();
        trunk_lib::commands::review::add_reply_inner(
            &store,
            &canonical,
            &id,
            "a reply",
            Delivery::Send,
            1_001,
        )
        .unwrap();
        id
    };

    // Wind the store back to v7's shape and let the ladder run v8 over real data.
    {
        let conn = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
        common::review_schema::undo_steps_after(&conn, 10);
        conn.execute_batch(
            "ALTER TABLE threads DROP COLUMN pin_block;
             ALTER TABLE threads DROP COLUMN pin_ordinal;
             ALTER TABLE threads DROP COLUMN resolved_start_line;
             DROP TABLE thread_history;
             DROP TABLE minted_snapshots;
             DROP TABLE legacy_snapshot_candidates;
             PRAGMA user_version = 7;",
        )
        .unwrap();
    }

    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let threads = list_threads_inner(&store, &canonical, None).unwrap();
    let thread = threads
        .iter()
        .find(|t| t.id == thread_id)
        .expect("the thread");
    assert_eq!(
        thread.replies.len(),
        1,
        "a schema rebuild must not cascade every reply out of the store",
    );
}

/// A current-file thread anchors to the file's content, so what it stores is
/// the block the user selected and which occurrence of it they picked. There is
/// no commit: the file is read from the working tree.
#[test]
fn a_current_file_thread_stores_its_pinned_block_and_ordinal() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let id = submit_thread_inner(
        &store,
        &canonical,
        SubmitThreadRequest {
            whole_file: false,
            text: "pin this".into(),
            anchor: None,
            commit_oid: None,
            content_pin: Some(trunk_review::types::ContentPin {
                file_path: "src/main.rs".into(),
                block: "fn main() {}".into(),
                ordinal: 1,
                start_line: 7,
                end_line: 7,
            }),
            cached_excerpt: Some("fn main() {}".into()),
            clears_draft: true,
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap();

    let threads = list_threads_inner(&store, &canonical, None).unwrap();
    let thread = threads.iter().find(|t| t.id == id).expect("the thread");
    assert_eq!(
        thread
            .content_pin
            .as_ref()
            .map(|p| (p.block.as_str(), p.ordinal)),
        Some(("fn main() {}", 1)),
        "the pinned block and the occurrence the user picked must both survive the round trip",
    );
}

#[test]
fn submit_with_no_active_review_creates_one() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit_thread_inner(&store, &canonical, submission("looks wrong"), 1_000).unwrap();

    let reviews = store
        .read(|c| reviewdb::reviews::list(c, &canonical))
        .unwrap();
    assert_eq!(
        reviews.len(),
        1,
        "a gesture with no active review creates one"
    );
    assert_eq!(
        reviews[0].state,
        ReviewState::Open,
        "the comment that created the review went live with it",
    );
    assert_eq!(reviews[0].thread_count, 1);
}

#[test]
fn a_submitted_thread_survives_a_restart() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        submit_thread_inner(&store, &canonical, submission("still here?"), 1_000).unwrap();
    }

    let reopened = reviewdb::open(ctx.data_dir()).unwrap();

    let reviews = reopened
        .read(|c| reviewdb::reviews::list(c, &canonical))
        .unwrap();
    assert_eq!(reviews.len(), 1);
    let threads = reopened
        .read(|c| reviewdb::threads::list_for_review(c, &reviews[0].id, Channel::Human))
        .unwrap();
    assert_eq!(threads.len(), 1);
    assert_eq!(threads[0].text, "still here?");
    assert_eq!(
        threads[0].anchor.as_ref().unwrap().start_line,
        12,
        "the anchor must round-trip through the store, not just the body",
    );
}

#[test]
fn a_listed_thread_carries_the_time_it_was_submitted() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, submission("when was this?"), 1_234).unwrap();

    let threads = list_threads_inner(&store, &canonical, None).unwrap();

    assert_eq!(
        threads[0].created_at, 1_234,
        "the card shows how long ago the root comment was written",
    );
}

/// Captures before 2026-10-06 kept libgit2's newline on every diff line and
/// joined them with another, so a stored excerpt holds an empty line after each.
#[test]
fn a_listed_diff_excerpt_holds_no_empty_line_a_diff_cannot_have() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let doubled = SubmitThreadRequest {
        cached_excerpt: Some("-let x = 1;\n\n+let x = 2;\n\n \n".to_string()),
        ..submission("doubled")
    };
    submit_thread_inner(&store, &canonical, doubled, 1_000).unwrap();

    let threads = list_threads_inner(&store, &canonical, None).unwrap();

    assert_eq!(
        threads[0].cached_excerpt.as_deref(),
        Some("-let x = 1;\n+let x = 2;\n "),
        "every diff line carries a prefix, so only the empty lines go",
    );
}

fn full_file_submission(excerpt: &str, start_line: u32, end_line: u32) -> SubmitThreadRequest {
    SubmitThreadRequest {
        anchor: Some(Anchor {
            source: Source::FullFile,
            start_line,
            end_line,
            ..diff_anchor()
        }),
        cached_excerpt: Some(excerpt.to_string()),
        ..submission("full file")
    }
}

#[test]
fn a_whole_file_thread_reads_back_as_about_the_whole_file() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let whole = SubmitThreadRequest {
        whole_file: true,
        ..full_file_submission("a\nb\nc", 1, 3)
    };
    submit_thread_inner(&store, &canonical, whole, 1_000).unwrap();

    let threads = list_threads_inner(&store, &canonical, None).unwrap();

    assert!(threads[0].whole_file);
}

#[test]
fn a_whole_file_thread_keeps_none_of_the_file_as_its_excerpt() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let whole = SubmitThreadRequest {
        whole_file: true,
        ..full_file_submission("a\nb\nc", 1, 3)
    };
    submit_thread_inner(&store, &canonical, whole, 1_000).unwrap();

    let threads = list_threads_inner(&store, &canonical, None).unwrap();

    assert_eq!(threads[0].cached_excerpt, None);
}

#[test]
fn a_thread_saved_before_whole_file_comments_reads_back_as_about_its_lines() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(
        &store,
        &canonical,
        full_file_submission("a\nb\nc", 1, 3),
        1_000,
    )
    .unwrap();
    drop(store);
    let conn = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
    common::review_schema::undo_steps_after(&conn, 12);
    conn.execute_batch("PRAGMA user_version = 12;").unwrap();
    drop(conn);

    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let threads = list_threads_inner(&store, &canonical, None).unwrap();

    assert!(!threads[0].whole_file);
}

#[test]
fn a_line_range_thread_reads_back_as_about_its_lines() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(
        &store,
        &canonical,
        full_file_submission("a\nb\nc", 1, 3),
        1_000,
    )
    .unwrap();

    let threads = list_threads_inner(&store, &canonical, None).unwrap();

    assert!(!threads[0].whole_file);
}

/// The same doubling reached full-file captures, where an empty line can also
/// be the file's own, so only the range can tell the two shapes apart.
#[test]
fn a_listed_full_file_excerpt_loses_the_doubled_newlines_of_its_capture() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let doubled = full_file_submission("a\n\n\n\n… 3 lines unchanged …\nb\n", 10, 15);
    submit_thread_inner(&store, &canonical, doubled, 1_000).unwrap();

    let threads = list_threads_inner(&store, &canonical, None).unwrap();

    assert_eq!(
        threads[0].cached_excerpt.as_deref(),
        Some("a\n\n… 3 lines unchanged …\nb"),
    );
}

#[test]
fn a_listed_full_file_excerpt_keeps_the_file_s_own_empty_lines() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(
        &store,
        &canonical,
        full_file_submission("a\n\nb", 10, 12),
        1_000,
    )
    .unwrap();

    let threads = list_threads_inner(&store, &canonical, None).unwrap();

    assert_eq!(threads[0].cached_excerpt.as_deref(), Some("a\n\nb"));
}

/// An anchor arrives over IPC without a validating constructor, so a stored
/// range can run backwards; listing it must not fail.
#[test]
fn a_listed_full_file_excerpt_with_a_reversed_range_keeps_its_stored_text() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(
        &store,
        &canonical,
        full_file_submission("a\n\nb", 12, 10),
        1_000,
    )
    .unwrap();

    let threads = list_threads_inner(&store, &canonical, None).unwrap();

    assert_eq!(threads[0].cached_excerpt.as_deref(), Some("a\n\nb"));
}

/// A line followed by code rather than an empty one breaks the doubled shape,
/// so the excerpt is the file's own and stays, even where dropping its other
/// empty lines would happen to fit the range.
#[test]
fn a_listed_full_file_excerpt_that_is_not_doubled_throughout_keeps_its_stored_text() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(
        &store,
        &canonical,
        full_file_submission("a\n\nb\nc", 10, 12),
        1_000,
    )
    .unwrap();

    let threads = list_threads_inner(&store, &canonical, None).unwrap();

    assert_eq!(threads[0].cached_excerpt.as_deref(), Some("a\n\nb\nc"));
}

#[test]
fn a_listed_full_file_excerpt_that_neither_form_fits_keeps_its_stored_text() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(
        &store,
        &canonical,
        full_file_submission("a\n\nb\n", 10, 12),
        1_000,
    )
    .unwrap();

    let threads = list_threads_inner(&store, &canonical, None).unwrap();

    assert_eq!(threads[0].cached_excerpt.as_deref(), Some("a\n\nb\n"));
}

#[test]
fn a_second_submit_lands_in_the_same_review() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit_thread_inner(&store, &canonical, submission("first"), 1_000).unwrap();
    submit_thread_inner(&store, &canonical, submission("second"), 1_000).unwrap();

    let reviews = store
        .read(|c| reviewdb::reviews::list(c, &canonical))
        .unwrap();
    assert_eq!(
        reviews.len(),
        1,
        "auto-creation fires only when there is no active review",
    );
    assert_eq!(reviews[0].thread_count, 2);
}

#[test]
fn one_repos_threads_do_not_leak_into_another() {
    let ctx = TestContext::new_empty();
    let other = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let other_canonical = other.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit_thread_inner(&store, &canonical, submission("mine"), 1_000).unwrap();

    assert_eq!(
        store
            .read(|c| reviewdb::reviews::list(c, &other_canonical))
            .unwrap()
            .len(),
        0,
        "one database holds every repo, so the repo_path column is the isolation",
    );
}

// ── Milestone 2, Task 1: replies table, v2 migration, cascade delete ────────

#[test]
fn a_reply_survives_a_restart() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let thread_id = {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        let id = submit_thread_inner(&store, &canonical, submission("root"), 1_000).unwrap();
        store
            .write(|tx| {
                reviewdb::replies::add(
                    tx,
                    &canonical,
                    &id,
                    "a reply",
                    Channel::Human,
                    Delivery::Send,
                    1_001,
                )
            })
            .unwrap();
        id
    };

    let reopened = reviewdb::open(ctx.data_dir()).unwrap();
    let replies = reopened
        .read(|c| {
            reviewdb::replies::list_for_threads(c, std::slice::from_ref(&thread_id), Channel::Human)
        })
        .unwrap();
    let replies = replies.get(&thread_id).cloned().unwrap_or_default();

    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0].text, "a reply");
    assert_eq!(replies[0].channel, Channel::Human);
    assert_eq!(replies[0].thread_id, thread_id);
}

/// A frozen snapshot of the v1 DDL that later rungs read, written directly so
/// this test proves the migration is additive against a REAL v1 store rather
/// than one this build already upgraded on the way in.
const V1_SNAPSHOT: &str = r"
CREATE TABLE reviews (
    id         TEXT PRIMARY KEY,
    repo_path  TEXT    NOT NULL,
    title      TEXT    NOT NULL,
    published  INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE threads (
    id          TEXT PRIMARY KEY,
    review_id   TEXT    NOT NULL REFERENCES reviews(id) ON DELETE CASCADE,
    body        TEXT    NOT NULL,
    channel     TEXT    NOT NULL CHECK (channel IN ('human', 'agent')),
    state       TEXT    NOT NULL DEFAULT 'open'
                CHECK (state IN ('open', 'addressed', 'done', 'dismissed')),
    stale       INTEGER NOT NULL DEFAULT 0,
    anchor_kind TEXT    NOT NULL CHECK (anchor_kind IN ('diff', 'commit', 'none')),
    commit_oid  TEXT,
    file_path   TEXT,
    source      TEXT CHECK (source IS NULL OR source IN ('Diff', 'FullFile')),
    side        TEXT CHECK (side IS NULL OR side IN ('Old', 'New')),
    start_line  INTEGER,
    end_line    INTEGER,
    excerpt     TEXT,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL
);

CREATE TABLE review_commits (
    review_id TEXT    NOT NULL REFERENCES reviews(id) ON DELETE CASCADE,
    oid       TEXT    NOT NULL,
    position  INTEGER NOT NULL,
    PRIMARY KEY (review_id, oid)
);

CREATE TABLE drafts (
    repo_path   TEXT PRIMARY KEY,
    body        TEXT    NOT NULL,
    anchor_kind TEXT    NOT NULL CHECK (anchor_kind IN ('diff', 'commit', 'none')),
    commit_oid  TEXT,
    file_path   TEXT,
    source      TEXT CHECK (source IS NULL OR source IN ('Diff', 'FullFile')),
    side        TEXT CHECK (side IS NULL OR side IN ('Old', 'New')),
    start_line  INTEGER,
    end_line    INTEGER,
    updated_at  INTEGER NOT NULL
);

CREATE TABLE repo_snapshots (
    repo_path            TEXT PRIMARY KEY,
    working_tree_snapshot TEXT,
    index_snapshot        TEXT,
    updated_at            INTEGER NOT NULL
);

PRAGMA user_version = 1;
";

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn migrates_v1_to_v2_additively() {
    let dir = tempfile::tempdir().unwrap();
    {
        let conn = rusqlite::Connection::open(dir.path().join(reviewdb::DB_FILE)).unwrap();
        conn.execute_batch(V1_SNAPSHOT).unwrap();
        conn.execute(
            "INSERT INTO reviews (id, repo_path, title, published, created_at, updated_at)
             VALUES ('REVIEW01', '/repo', 'title', 0, 1000, 1000)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO threads (id, review_id, body, channel, anchor_kind, created_at, updated_at)
             VALUES ('THREAD01', 'REVIEW01', 'pre-existing', 'human', 'none', 1000, 1000)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO review_commits (review_id, oid, position)
             VALUES ('REVIEW01', 'oldoid', 0)",
            [],
        )
        .unwrap();
    }

    let store = reviewdb::open(dir.path()).unwrap();

    let version = store.read(reviewdb::schema::user_version).unwrap();
    assert_eq!(version, reviewdb::schema::CURRENT_VERSION);

    let reviews = store
        .read(|c| reviewdb::reviews::list(c, std::path::Path::new("/repo")))
        .unwrap();
    assert_eq!(reviews.len(), 1, "a v1 review must survive the migration");

    assert_eq!(
        store
            .read(|c| reviewdb::commits::list(c, "REVIEW01"))
            .unwrap(),
        vec![member("oldoid", "")],
        "a pre-v3 commit row survives with an empty stored subject",
    );

    let reply_id = store
        .write(|tx| {
            reviewdb::replies::add(
                tx,
                std::path::Path::new("/repo"),
                "THREAD01",
                "a v2 reply",
                Channel::Human,
                Delivery::Send,
                1_001,
            )
        })
        .unwrap();
    let replies = store
        .read(|c| reviewdb::replies::list_for_threads(c, &["THREAD01".to_string()], Channel::Human))
        .unwrap();
    assert_eq!(
        replies
            .get("THREAD01")
            .map(|rs| rs.iter().map(|r| &r.id).collect::<Vec<_>>())
            .unwrap_or_default(),
        vec![&reply_id],
        "the new replies table must be usable against a pre-existing thread",
    );
}

#[test]
fn deleting_a_held_thread_cascades_to_replies() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit_thread_inner(&store, &canonical, held("root"), 1_000).unwrap();
    store
        .write(|tx| {
            reviewdb::replies::add(
                tx,
                &canonical,
                &thread_id,
                "a reply",
                Channel::Human,
                Delivery::Hold,
                1_001,
            )
        })
        .unwrap();

    store
        .write(|tx| reviewdb::threads::delete(tx, &canonical, &thread_id))
        .unwrap();

    let replies = store
        .read(|c| {
            reviewdb::replies::list_for_threads(c, std::slice::from_ref(&thread_id), Channel::Human)
        })
        .unwrap();
    assert!(
        replies.get(&thread_id).is_none_or(std::vec::Vec::is_empty),
        "deleting a thread must take its replies with it (ON DELETE CASCADE)",
    );
}

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn each_thread_gets_only_its_own_replies() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_a = submit_thread_inner(&store, &canonical, submission("thread a"), 1_000).unwrap();
    let thread_b = submit_thread_inner(&store, &canonical, submission("thread b"), 1_001).unwrap();
    store
        .write(|tx| {
            reviewdb::replies::add(
                tx,
                &canonical,
                &thread_a,
                "reply on a",
                Channel::Human,
                Delivery::Send,
                1_002,
            )
        })
        .unwrap();
    store
        .write(|tx| {
            reviewdb::replies::add(
                tx,
                &canonical,
                &thread_b,
                "reply on b",
                Channel::Human,
                Delivery::Send,
                1_003,
            )
        })
        .unwrap();

    let by_thread = store
        .read(|c| {
            reviewdb::replies::list_for_threads(
                c,
                &[thread_a.clone(), thread_b.clone()],
                Channel::Human,
            )
        })
        .unwrap();

    let texts_a: Vec<&str> = by_thread[&thread_a]
        .iter()
        .map(|r| r.text.as_str())
        .collect();
    let texts_b: Vec<&str> = by_thread[&thread_b]
        .iter()
        .map(|r| r.text.as_str())
        .collect();
    assert_eq!(
        texts_a,
        vec!["reply on a"],
        "thread a must not see thread b's reply"
    );
    assert_eq!(
        texts_b,
        vec!["reply on b"],
        "thread b must not see thread a's reply"
    );
}

#[test]
fn replies_keep_their_insertion_order_within_one_second() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit_thread_inner(&store, &canonical, submission("root"), 1_000).unwrap();

    // The same pinned timestamp for all three: ordering must not fall through to
    // the random id, which would sort them by a coin flip.
    for text in ["first", "second", "third"] {
        store
            .write(|tx| {
                reviewdb::replies::add(
                    tx,
                    &canonical,
                    &thread_id,
                    text,
                    Channel::Human,
                    Delivery::Send,
                    1_001,
                )
            })
            .unwrap();
    }

    let by_thread = store
        .read(|c| {
            reviewdb::replies::list_for_threads(c, std::slice::from_ref(&thread_id), Channel::Human)
        })
        .unwrap();
    let texts: Vec<&str> = by_thread[&thread_id]
        .iter()
        .map(|r| r.text.as_str())
        .collect();
    assert_eq!(texts, vec!["first", "second", "third"]);
}

// ── Unread signalling: which replies the app has shown ──────────────────────

fn reply_from(
    store: &reviewdb::Store,
    repo: &std::path::Path,
    thread_id: &str,
    channel: Channel,
) -> String {
    store
        .write(|tx| {
            reviewdb::replies::add(
                tx,
                repo,
                thread_id,
                "a reply",
                channel,
                Delivery::Send,
                1_001,
            )
        })
        .unwrap()
}

fn seen(store: &reviewdb::Store, thread_id: &str, reply_id: &str) -> bool {
    let by_thread = store
        .read(|c| reviewdb::replies::list_for_threads(c, &[thread_id.to_string()], Channel::Human))
        .unwrap();

    by_thread[thread_id]
        .iter()
        .find(|r| r.id == reply_id)
        .unwrap()
        .seen
}

#[test]
fn an_agent_reply_arrives_unseen() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit_thread_inner(&store, &canonical, submission("root"), 1_000).unwrap();

    let reply_id = reply_from(&store, &canonical, &thread_id, Channel::Agent);

    assert!(!seen(&store, &thread_id, &reply_id));
}

#[test]
fn a_human_reply_arrives_seen() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit_thread_inner(&store, &canonical, submission("root"), 1_000).unwrap();

    let reply_id = reply_from(&store, &canonical, &thread_id, Channel::Human);

    assert!(seen(&store, &thread_id, &reply_id));
}

#[test]
fn marking_an_agent_reply_seen_reads_it_back_seen() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit_thread_inner(&store, &canonical, submission("root"), 1_000).unwrap();
    let reply_id = reply_from(&store, &canonical, &thread_id, Channel::Agent);

    let changed = store
        .write(|tx| reviewdb::replies::mark_seen(tx, &canonical, std::slice::from_ref(&reply_id)))
        .unwrap();

    assert_eq!(changed, 1);
    assert!(seen(&store, &thread_id, &reply_id));
}

#[test]
fn marking_a_seen_reply_again_changes_nothing() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit_thread_inner(&store, &canonical, submission("root"), 1_000).unwrap();
    let reply_id = reply_from(&store, &canonical, &thread_id, Channel::Agent);
    let ids = [reply_id];
    store
        .write(|tx| reviewdb::replies::mark_seen(tx, &canonical, &ids))
        .unwrap();

    let changed = store
        .write(|tx| reviewdb::replies::mark_seen(tx, &canonical, &ids))
        .unwrap();

    assert_eq!(changed, 0);
}

#[test]
fn marking_seen_leaves_another_repositorys_reply_unseen() {
    let ctx = TestContext::new_empty();
    let other = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let other_canonical = other.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let other_thread =
        submit_thread_inner(&store, &other_canonical, submission("root"), 1_000).unwrap();
    let other_reply = reply_from(&store, &other_canonical, &other_thread, Channel::Agent);

    let changed = store
        .write(|tx| {
            reviewdb::replies::mark_seen(tx, &canonical, std::slice::from_ref(&other_reply))
        })
        .unwrap();

    assert_eq!(changed, 0);
    assert!(!seen(&store, &other_thread, &other_reply));
}

#[test]
fn marking_seen_leaves_a_human_reply_the_store_holds_unseen() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit_thread_inner(&store, &canonical, submission("root"), 1_000).unwrap();
    let reply_id = reply_from(&store, &canonical, &thread_id, Channel::Human);
    rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE))
        .unwrap()
        .execute("UPDATE replies SET seen = 0 WHERE id = ?1", [&reply_id])
        .unwrap();

    let changed = store
        .write(|tx| reviewdb::replies::mark_seen(tx, &canonical, std::slice::from_ref(&reply_id)))
        .unwrap();

    assert_eq!(
        changed, 0,
        "only the app showing an agent reply marks it seen"
    );
    assert!(!seen(&store, &thread_id, &reply_id));
}

#[test]
fn marking_no_replies_seen_changes_nothing() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let changed = store
        .write(|tx| reviewdb::replies::mark_seen(tx, &canonical, &[]))
        .unwrap();

    assert_eq!(changed, 0);
}

#[test]
fn an_agent_reply_saved_before_unread_signalling_reads_seen() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit_thread_inner(&store, &canonical, submission("root"), 1_000).unwrap();
    let reply_id = reply_from(&store, &canonical, &thread_id, Channel::Agent);
    drop(store);
    let conn = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
    common::review_schema::undo_steps_after(&conn, 14);
    conn.execute_batch("PRAGMA user_version = 14;").unwrap();
    drop(conn);

    let store = reviewdb::open(ctx.data_dir()).unwrap();

    assert!(seen(&store, &thread_id, &reply_id));
}

// ── Milestone 2, Task 3: replying from the UI ────────────────────────────────

#[test]
fn a_ui_reply_is_attributed_human() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit_thread_inner(&store, &canonical, submission("root"), 1_000).unwrap();

    trunk_lib::commands::review::add_reply_inner(
        &store,
        &canonical,
        &thread_id,
        "a reply",
        Delivery::Send,
        1_001,
    )
    .unwrap();

    let threads = list_threads_inner(&store, &canonical, None).unwrap();
    let thread = threads.iter().find(|t| t.id == thread_id).unwrap();
    assert_eq!(thread.replies.len(), 1);
    assert_eq!(thread.replies[0].channel, Channel::Human);
    assert_eq!(thread.replies[0].text, "a reply");
}

#[test]
fn a_reply_aimed_at_another_repos_thread_is_refused() {
    let ctx = TestContext::new_empty();
    let other = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let other_canonical = other.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let other_thread_id =
        submit_thread_inner(&store, &other_canonical, submission("root"), 1_000).unwrap();

    let err = trunk_lib::commands::review::add_reply_inner(
        &store,
        &canonical,
        &other_thread_id,
        "planted",
        Delivery::Send,
        1_001,
    )
    .unwrap_err();

    assert_eq!(err.code, Code::NotFound);
}

// ── Task 4: per-repo snapshot rows ───────────────────────────────────────────

use trunk_lib::commands::review::{
    ensure_review_snapshot_inner, read_snapshots_inner, recompute_ref_staleness,
    recompute_staleness, resolve_thread_refs_inner, submit_current_file_thread_inner,
    submit_thread_into, sweep_once, sweep_unanchored_pins,
};
use trunk_review::snapshot::{SnapshotKind, pinned_snapshot_oids};

#[test]
fn ensure_snapshot_reuses_the_repos_prior_oid() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let first =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    let second =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();

    assert_eq!(
        first, second,
        "an unchanged worktree must reuse the stored snapshot — without a prior, \
         get-or-create degenerates and every submit mints a fresh snapshot commit",
    );
}

#[test]
fn a_stored_snapshot_the_repo_no_longer_holds_is_minted_again() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let collected = "58838e427dca16fb2e2f16f53934bd91064b43b0";
    store
        .write(|tx| {
            reviewdb::snapshots::set(tx, &canonical, SnapshotKind::Workdir, collected, 1_000)
        })
        .unwrap();

    let minted =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
            .unwrap();

    let repo = git2::Repository::open(ctx.path()).unwrap();
    assert_ne!(minted, collected);
    assert!(
        repo.find_commit(git2::Oid::from_str(&minted).unwrap())
            .is_ok(),
        "a gc'd or rebuilt repo must still take a comment on its working tree",
    );
}

#[test]
fn a_changed_worktree_mints_a_fresh_snapshot() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let first =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited again").unwrap();
    let second =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();

    assert_ne!(
        first, second,
        "a changed tree supersedes the prior snapshot"
    );
    assert_eq!(
        read_snapshots_inner(&store, &canonical)
            .unwrap()
            .working_tree_snapshot,
        Some(second),
        "the stored pointer tracks the latest snapshot",
    );
}

#[test]
fn snapshots_are_per_repo_not_per_review() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let oid =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    // A second review for the same repo — the snapshot is not scoped to either.
    let second_review = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("another"), 0))
        .unwrap();
    store
        .write(|tx| reviewdb::reviews::set_active(tx, &canonical, &second_review))
        .unwrap();

    assert_eq!(
        read_snapshots_inner(&store, &canonical)
            .unwrap()
            .working_tree_snapshot,
        Some(oid),
        "switching the active review must not change which snapshot the repo is pinned to",
    );
}

#[test]
fn the_two_snapshot_kinds_are_tracked_apart() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let workdir =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    let index =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Index, 1_000)
            .unwrap();

    let stored = read_snapshots_inner(&store, &canonical).unwrap();
    assert_eq!(stored.working_tree_snapshot, Some(workdir));
    assert_eq!(stored.index_snapshot, Some(index));
    assert_ne!(
        stored.working_tree_snapshot, stored.index_snapshot,
        "an unstaged comment dedups against the workdir tree, a staged one against the index",
    );
}

// ── Milestone 3, Task 7: the store revision counter ─────────────────────────

/// The poll emits only when `store_revision` moved (plan §3): every mutation
/// bumps it, EXCEPT the per-keystroke draft autosave — a draft bump would
/// refetch every thread several times a second while the user types.
#[test]
fn every_write_bumps_the_revision_except_the_draft_autosave() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let before = store.read(reviewdb::revision).unwrap();

    submit_thread_inner(&store, &canonical, submission("bump"), 1_000).unwrap();
    let after_thread = store.read(reviewdb::revision).unwrap();
    assert!(
        after_thread > before,
        "a thread submit must move the revision ({before} -> {after_thread})",
    );

    trunk_lib::commands::review::save_draft_inner(
        &store,
        &canonical,
        "typing…",
        None,
        false,
        1_001,
    )
    .unwrap();
    assert_eq!(
        store.read(reviewdb::revision).unwrap(),
        after_thread,
        "the draft autosave must not move the revision",
    );
}

// ── Milestone 3, watch verb: the store's event feed ─────────────────────────

/// The event-driven counterpart of the poll (João 2026-08-31): the writer
/// rings a unix-socket doorbell, `store_revision` decides whether the wakeup
/// means anything. No timer anywhere in the production path, and none in
/// these tests either: `sync` blocks until every ring delivered so far has
/// been processed, so each assertion below is about what the subscriber did
/// rather than about how long the test was willing to wait.
#[test]
fn store_events_fire_on_a_foreign_commit() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir()).unwrap();
    let events = reviewdb::events::subscribe(ctx.data_dir()).unwrap();

    let foreign = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(
        &foreign,
        &canonical,
        submission("from another process"),
        1_000,
    )
    .unwrap();

    assert!(events.sync(), "the feed must still be live");
    assert!(
        matches!(
            events.try_recv(),
            Some(reviewdb::events::StoreEvent::Changed { .. }),
        ),
        "a foreign revision-bumping commit must produce an event",
    );
}

/// The listener's half of the contract, which the two tests above cannot
/// reach: they assert that a quiet write never rings, so the listener never
/// runs. Here the doorbell is rung with no write behind it at all. The
/// module's promise is that a coalesced or spurious ring is verified against
/// `store_meta.revision` and discarded, so nothing is announced.
#[test]
fn store_events_ignore_a_ring_with_no_commit_behind_it() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    reviewdb::open(ctx.data_dir()).unwrap();
    let events = reviewdb::events::subscribe(ctx.data_dir()).unwrap();

    reviewdb::events::ring(ctx.data_dir());

    assert!(events.sync(), "the feed must still be live");
    assert!(
        events.try_recv().is_none(),
        "a ring with no revision movement behind it must announce nothing",
    );
}

/// The other half of that promise: two bumping writes must leave the
/// subscriber announcing the revision it ended at, not the one it passed
/// through. The listener compares against `store_meta.revision` rather than
/// counting doorbells, so however the two rings interleave with the two
/// commits, what it reports is where the store actually is.
#[test]
fn store_events_announce_where_two_commits_left_the_store() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir()).unwrap();
    let events = reviewdb::events::subscribe(ctx.data_dir()).unwrap();

    let foreign = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&foreign, &canonical, submission("first"), 1_000).unwrap();
    submit_thread_inner(&foreign, &canonical, submission("second"), 1_000).unwrap();

    assert!(events.sync(), "the feed must still be live");
    let revision = reviewdb::open(ctx.data_dir())
        .unwrap()
        .read(reviewdb::revision)
        .unwrap();

    // Drain: the two rings may arrive as two events or as one, depending on
    // whether the listener got to the first before the second landed. Both
    // are correct. What must hold is where the subscriber ends up.
    let mut last_seen = None;
    while let Some(event) = events.try_recv() {
        match event {
            reviewdb::events::StoreEvent::Changed { revision } => last_seen = Some(revision),
            reviewdb::events::StoreEvent::Refused => panic!("unexpected event: Refused"),
        }
    }

    assert_eq!(
        last_seen,
        Some(revision),
        "the last announced revision must be where the two commits left the store",
    );
    assert_eq!(
        events.baseline(),
        Some(revision),
        "and the subscriber must have accounted for it",
    );
}

/// The window TRUNK-57 found open in the poll: a write landing between the
/// subscriber starting up and its listener first running. Here the socket is
/// bound before the baseline revision is read, so such a write is either
/// already in the baseline or queued in the socket backlog — never lost.
///
/// The assertion is the invariant, not the event. A test that accepted both
/// an event and no event would pass with the window reopened, because a lost
/// commit and a commit already in the baseline both show up as no event. What
/// separates them is the baseline itself: if nothing was announced, the
/// commit must already be inside it. `baseline` exposes that, so the two
/// cases are told apart rather than both waved through.
#[test]
fn store_events_survive_a_commit_racing_the_subscribe() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir()).unwrap();
    let before = reviewdb::open(ctx.data_dir())
        .unwrap()
        .read(reviewdb::revision)
        .unwrap();
    let foreign = reviewdb::open(ctx.data_dir()).unwrap();

    let writing = std::thread::spawn(move || {
        submit_thread_inner(&foreign, &canonical, submission("racing"), 1_000).unwrap();
    });
    let events = reviewdb::events::subscribe(ctx.data_dir()).unwrap();
    writing.join().unwrap();

    assert!(events.sync(), "the feed must still be live");
    let revision = reviewdb::open(ctx.data_dir())
        .unwrap()
        .read(reviewdb::revision)
        .unwrap();
    assert_ne!(
        revision, before,
        "the racing commit must have bumped the revision, or this test races nothing",
    );
    match events.try_recv() {
        // The commit landed after the baseline: it must have been announced.
        Some(reviewdb::events::StoreEvent::Changed { revision: seen }) => {
            assert_eq!(
                seen, revision,
                "the announced revision must be the current one"
            );
        }
        // Nothing was announced, so the only way the commit was not lost is
        // that the baseline already contained it. This is the arm that fails
        // when the socket binds after the baseline is read.
        None => {
            assert_eq!(
                events.baseline(),
                Some(revision),
                "a commit that produced no event must already be in the baseline",
            );
        }
        other => panic!("unexpected event: {other:?}"),
    }
}

/// A peer that connects and never writes must not be able to stall the feed.
/// `identify` reads the connection to tell a barrier from a doorbell, and a
/// read with no deadline would park the listener thread forever: the loop
/// never reaches `accept` again, every later doorbell goes unread, and a
/// running watch goes deaf without erroring. The read therefore gives up,
/// and a peer that says nothing in time is treated as the doorbell it
/// most likely is.
#[test]
fn store_events_survive_a_peer_that_connects_and_says_nothing() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir()).unwrap();
    let events = reviewdb::events::subscribe(ctx.data_dir()).unwrap();

    let socket = std::fs::read_dir(ctx.data_dir().join("w"))
        .unwrap()
        .filter_map(std::result::Result::ok)
        .map(|entry| entry.path())
        .find(|path| path.extension().and_then(|e| e.to_str()) == Some("sock"))
        .expect("the subscriber's socket");
    // Held open for the rest of the test by scope alone: the listener must be
    // wedged on it while the commit below rings.
    let _mute = std::os::unix::net::UnixStream::connect(&socket).unwrap();

    // A real commit behind the mute peer. If the listener is stuck on it,
    // this doorbell is never processed and the event never arrives.
    let foreign = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(
        &foreign,
        &canonical,
        submission("behind a mute peer"),
        1_000,
    )
    .unwrap();

    // The barrier is the assertion everywhere else in this file, but here it
    // is the thing under test: a wedged listener never acknowledges, so a
    // bare `sync()` would hang instead of failing. Run it on its own thread
    // and give it a deadline, so the wedge is reported rather than waited on.
    let (done, settled) = std::sync::mpsc::channel();
    let barrier = std::thread::spawn(move || {
        let live = events.sync();
        let event = events.try_recv();
        let _ = done.send(());
        (live, event)
    });
    assert!(
        settled
            .recv_timeout(std::time::Duration::from_secs(10))
            .is_ok(),
        "a silent peer must not stall the listener: the feed stopped answering",
    );
    let (live, event) = barrier.join().unwrap();

    assert!(live, "the feed must still be live");
    assert!(
        matches!(event, Some(reviewdb::events::StoreEvent::Changed { .. })),
        "a commit behind a silent peer must still be announced",
    );
}

/// Connect without ever blocking, so a full accept queue is reported rather
/// than waited on. `UnixStream::connect` sleeps instead on Linux.
///
/// The returned stream is held only to keep its slot in the queue occupied.
fn nonblocking_connect(path: &std::path::Path) -> std::io::Result<std::os::unix::net::UnixStream> {
    use std::os::fd::FromRawFd;

    // SAFETY: `socket` returns an owned descriptor or -1. On success it is
    // handed straight to `UnixStream`, which closes it on drop; on failure
    // there is nothing to close.
    let fd = unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: `fd` is the descriptor just created and is not owned elsewhere.
    let stream = unsafe { std::os::unix::net::UnixStream::from_raw_fd(fd) };
    stream.set_nonblocking(true)?;

    let mut addr: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    addr.sun_family = libc::sa_family_t::try_from(libc::AF_UNIX).expect("AF_UNIX fits");
    let bytes = path.as_os_str().as_encoded_bytes();
    assert!(
        bytes.len() < std::mem::size_of_val(&addr.sun_path),
        "the subscriber's socket path does not fit in sockaddr_un",
    );
    for (slot, byte) in addr.sun_path.iter_mut().zip(bytes) {
        // The kernel wants the path's raw bytes back. A byte above 127 is a
        // reinterpretation here, not a narrowing, so a non-ASCII temp directory
        // still connects.
        *slot = byte.cast_signed();
    }

    // SAFETY: `addr` is a fully initialised `sockaddr_un` owned by this frame
    // and `fd` is still open, owned by `stream`.
    let rc = unsafe {
        libc::connect(
            fd,
            std::ptr::addr_of!(addr).cast::<libc::sockaddr>(),
            libc::socklen_t::try_from(std::mem::size_of::<libc::sockaddr_un>())
                .expect("the address size fits"),
        )
    };
    if rc == 0 {
        return Ok(stream);
    }
    Err(std::io::Error::last_os_error())
}

/// TRUNK-114: a live subscriber's socket must survive a failed doorbell.
///
/// `ring` deletes the socket of a peer it cannot connect to, reading the
/// failure as a subscriber that died without cleaning up. But a listener that
/// is merely busy fails a connect too: a bound socket whose accept queue is
/// full turns one away. Deleting on that answer unbinds a live subscriber — no
/// later `ring` can find it, because `ring` lists the directory the entry was
/// just removed from, and the feed goes deaf with no error anywhere.
///
/// The backlog is filled deliberately rather than waited on: the pending
/// connections are the observable state that makes the next connect fail, so
/// the race is driven, not raced.
#[test]
fn store_events_survive_a_doorbell_that_cannot_connect() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir()).unwrap();
    let events = reviewdb::events::subscribe(ctx.data_dir()).unwrap();

    let socket = std::fs::read_dir(ctx.data_dir().join("w"))
        .unwrap()
        .filter_map(std::result::Result::ok)
        .map(|entry| entry.path())
        .find(|path| path.extension().and_then(|e| e.to_str()) == Some("sock"))
        .expect("the subscriber's socket");

    // Wedge the listener on a peer that says nothing, so it stops draining the
    // backlog, then fill the queue until a fresh connection can no longer be
    // completed. That is the state a writer's doorbell has to survive.
    //
    // Filled with connections that cannot block: on Linux a blocking connect to
    // a full backlog sleeps forever instead of refusing.
    let mute = std::os::unix::net::UnixStream::connect(&socket).unwrap();
    let mut pending = Vec::new();
    loop {
        match nonblocking_connect(&socket) {
            Ok(stream) => pending.push(stream),
            Err(_) => break,
        }
        assert!(
            pending.len() < 10_000,
            "the accept queue never filled: this test can no longer create \
             the condition a doorbell has to survive",
        );
    }

    // A doorbell now meets a queue that will take no more. The subscriber is
    // alive, so its socket must still be there afterwards.
    reviewdb::events::ring(ctx.data_dir());

    assert!(
        socket.exists(),
        "a refused doorbell must not delete a live subscriber's socket: the \
         feed can never be rung again once the path is gone",
    );

    // And the feed must still work end to end once the wedge clears.
    drop(pending);
    drop(mute);
    let foreign = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&foreign, &canonical, submission("after a refusal"), 1_000).unwrap();

    assert!(events.sync(), "the feed must still be live");
    assert!(
        matches!(
            events.try_recv(),
            Some(reviewdb::events::StoreEvent::Changed { .. })
        ),
        "a commit after a refused doorbell must still be announced",
    );
}

/// `sync` must wait out a full accept queue rather than call the feed dead.
///
/// The queue is left full when `sync` is called, so the race the doorbell test
/// above only sometimes hits is this test's whole subject.
#[test]
fn sync_waits_out_a_full_accept_queue_instead_of_reporting_a_dead_feed() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    reviewdb::open(ctx.data_dir()).unwrap();
    let events = reviewdb::events::subscribe(ctx.data_dir()).unwrap();

    let socket = std::fs::read_dir(ctx.data_dir().join("w"))
        .unwrap()
        .filter_map(std::result::Result::ok)
        .map(|entry| entry.path())
        .find(|path| path.extension().and_then(|e| e.to_str()) == Some("sock"))
        .expect("the subscriber's socket");

    let mute = std::os::unix::net::UnixStream::connect(&socket).unwrap();
    let mut pending = Vec::new();
    loop {
        match nonblocking_connect(&socket) {
            Ok(stream) => pending.push(stream),
            Err(_) => break,
        }
        assert!(pending.len() < 10_000, "the accept queue never filled");
    }
    // Do not re-probe to confirm the queue is full: the listener is live and
    // frees a slot as it drains, so a probe can find it open again.
    assert!(
        !pending.is_empty(),
        "the accept queue refused the first connection, so nothing was queued \
         and sync would not have to wait for anything",
    );

    // Release the wedge and go straight into sync, with the queue still full.
    // A sync that gives up on one refusal fails here; one that waits for the
    // listener to drain succeeds.
    drop(pending);
    drop(mute);
    assert!(
        events.sync(),
        "sync read a full accept queue as a dead feed: a busy listener refuses \
         exactly as an absent one does, so one refusal cannot decide it",
    );
}

/// The other half of TRUNK-114: `ring` must still reclaim a socket whose
/// subscriber died without dropping it. `Drop` removes the file on any
/// orderly exit, so only a crash leaves one — and a crashed owner's path
/// refuses connections exactly as a busy live one does. The pid in the name
/// is what tells them apart, so this test names a pid that cannot be running.
#[test]
fn store_events_reclaim_a_socket_whose_owner_is_gone() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    reviewdb::open(ctx.data_dir()).unwrap();
    let ring_dir = ctx.data_dir().join("w");
    std::fs::create_dir_all(&ring_dir).unwrap();

    // A pid above the system's ceiling, so it is not merely free now but
    // cannot be running — `kill` answers ESRCH for it (pid 0 would not do:
    // it addresses the caller's process group and reports success). Bound
    // and leaked: the listener is dropped while the path stays, which is
    // what a crash leaves behind.
    let orphan = ring_dir.join("999999-0.sock");
    drop(std::os::unix::net::UnixListener::bind(&orphan).unwrap());
    assert!(
        orphan.exists(),
        "the leaked socket file is the precondition"
    );

    reviewdb::events::ring(ctx.data_dir());

    assert!(
        !orphan.exists(),
        "a socket whose owner is gone must be reclaimed, or every later ring \
         pays a failed connect for a subscriber that will never return",
    );
}

/// The bind-to-accept window `subscribe` documents (TRUNK-117) rests on one
/// kernel property: a socket that is bound but not yet being accepted on still
/// completes an incoming connection, queueing it until the listener starts.
/// `subscribe`'s doc comment argues from that property, and nothing tied the
/// argument to an executable check until this test.
///
/// The window is stood up directly rather than raced for: a socket bound and
/// held with no thread ever accepting on it is exactly the state `subscribe`
/// is in between its bind and its `thread::spawn`. A doorbell arriving then
/// must be delivered, not refused, so `ring` never reaches the branch that
/// could unlink it.
///
/// This is not the busy-listener case above. There a thread accepts and is
/// merely behind, and the connection is genuinely refused; the pid check is
/// what saves the socket. Here nothing has ever accepted and the connect
/// succeeds outright, which is the stronger guarantee and the one the doc
/// comment claims.
#[test]
fn a_doorbell_is_queued_by_a_socket_that_is_bound_but_not_yet_accepting() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    reviewdb::open(ctx.data_dir()).unwrap();
    let ring_dir = ctx.data_dir().join("w");
    std::fs::create_dir_all(&ring_dir).unwrap();

    // A subscriber caught mid-`subscribe`: this process owns the pid in the
    // name, and the listener is bound and held without ever accepting.
    let socket = ring_dir.join(format!("{}-0.sock", std::process::id()));
    let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();

    std::os::unix::net::UnixStream::connect(&socket).expect(
        "a socket bound but not yet accepted on must queue a doorbell rather \
         than refuse it: `subscribe` reads the store and allocates between its \
         bind and its spawn, and the window is only harmless because a \
         doorbell landing in it is still delivered",
    );

    reviewdb::events::ring(ctx.data_dir());

    assert!(
        socket.exists(),
        "a doorbell arriving before the listener accepts must not unlink the \
         subscriber: it is mid-`subscribe`, and deleting its path makes every \
         later ring blind to a feed that is about to come up",
    );

    // The queued connection is really there to be taken, which is what makes
    // the window lossless rather than merely non-destructive.
    listener
        .set_nonblocking(true)
        .expect("the listener accepts a mode change");
    listener
        .accept()
        .expect("the doorbell queued during the window must still be waiting");
}

#[test]
fn store_events_stay_silent_for_a_draft_autosave() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir()).unwrap();
    let events = reviewdb::events::subscribe(ctx.data_dir()).unwrap();

    let foreign = reviewdb::open(ctx.data_dir()).unwrap();
    trunk_lib::commands::review::save_draft_inner(
        &foreign,
        &canonical,
        "typing…",
        None,
        false,
        1_000,
    )
    .unwrap();

    assert!(events.sync(), "the feed must still be live");
    assert!(
        events.try_recv().is_none(),
        "a draft autosave commits without bumping the revision — no event",
    );
}

/// The poll tests below drive the loop rather than waiting on it: the test
/// supplies the ticker, so `run_cycle` returns only once that cycle's work is
/// done and every assertion is about what the loop did, not about how fast the
/// scheduler got to it. The wall clock made these fail under `cargo mutants`,
/// which saturates the machine (João 2026-08-31).
#[test]
fn poll_announces_a_foreign_commit_on_the_next_cycle() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir()).unwrap();
    let (emitted, changes) = std::sync::mpsc::channel();
    let (ticker, driver) = reviewdb::poll::ManualTicker::new();
    let _poll = reviewdb::poll::spawn_ticked(ctx.data_dir(), ticker, move || {
        let _ = emitted.send(());
    });

    let foreign = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(
        &foreign,
        &canonical,
        submission("from another process"),
        1_000,
    )
    .unwrap();

    assert!(driver.run_cycle(), "the poll must keep running");
    changes
        .try_recv()
        .expect("a foreign revision-bumping commit must be announced");
}

#[test]
fn poll_started_before_the_stores_directory_exists_announces_the_first_commit() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let never_opened = ctx.data_dir().join("on-a-machine-trunk-never-ran-on");
    let (emitted, changes) = std::sync::mpsc::channel();
    let (ticker, driver) = reviewdb::poll::ManualTicker::new();
    let _poll = reviewdb::poll::spawn_ticked(&never_opened, ticker, move || {
        let _ = emitted.send(());
    });

    let foreign = reviewdb::open(&never_opened).unwrap();
    submit_thread_inner(
        &foreign,
        &canonical,
        submission("the first comment on this machine"),
        1_000,
    )
    .unwrap();

    assert!(driver.run_cycle(), "the poll must keep running");
    changes
        .try_recv()
        .expect("the first commit to a store must be announced");
}

#[test]
fn poll_stays_silent_when_another_connection_only_creates_the_store() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let never_opened = ctx.data_dir().join("on-a-machine-trunk-never-ran-on");
    let (emitted, changes) = std::sync::mpsc::channel();
    let (ticker, driver) = reviewdb::poll::ManualTicker::new();
    let _poll = reviewdb::poll::spawn_ticked(&never_opened, ticker, move || {
        let _ = emitted.send(());
    });

    reviewdb::open(&never_opened).unwrap();

    assert!(driver.run_cycle(), "the poll must keep running");
    assert_eq!(
        changes.try_recv(),
        Err(std::sync::mpsc::TryRecvError::Empty),
        "an empty store holds nothing to read again"
    );
}

/// Pins the defect c625d134 fixed: the baseline must be read on the calling
/// thread, not the spawned one, or a foreign write landing before the spawned
/// thread is first scheduled is silently never announced. Asserts thread
/// identity rather than timing, so it cannot pass by winning a race.
#[test]
fn the_poll_baseline_is_read_on_the_calling_thread() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    reviewdb::open(ctx.data_dir()).unwrap();
    let calling_thread = std::thread::current().id();
    let (baseline_thread_tx, baseline_thread_rx) = std::sync::mpsc::channel();
    let (ticker, _driver) = reviewdb::poll::ManualTicker::new();

    let _poll = reviewdb::poll::spawn_ticked_observing_baseline_thread(
        ctx.data_dir(),
        ticker,
        || {},
        move |thread| {
            let _ = baseline_thread_tx.send(thread);
        },
    );

    let baseline_read_thread = baseline_thread_rx.recv().expect("the hook must fire");
    assert_eq!(
        baseline_read_thread, calling_thread,
        "the baseline must be read on the calling thread, not the spawned one",
    );
}

#[test]
fn a_draft_write_triggers_no_emit() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    reviewdb::open(ctx.data_dir()).unwrap();
    let (emitted, changes) = std::sync::mpsc::channel();
    let (ticker, driver) = reviewdb::poll::ManualTicker::new();
    let _poll = reviewdb::poll::spawn_ticked(ctx.data_dir(), ticker, move || {
        let _ = emitted.send(());
    });

    let foreign = reviewdb::open(ctx.data_dir()).unwrap();
    trunk_lib::commands::review::save_draft_inner(
        &foreign,
        &canonical,
        "typing…",
        None,
        false,
        1_000,
    )
    .unwrap();

    assert!(driver.run_cycle(), "the poll must keep running");
    assert!(
        changes.try_recv().is_err(),
        "the draft autosave moves data_version but not the revision — no emit",
    );
}

/// D4/grilled §7: an open-time-only check would let a still-running old app
/// keep refetching a store a newer CLI just migrated. Every access path
/// refuses — open, read, write — and the poll stops instead of re-observing
/// the refusal every 300 ms.
#[test]
fn a_newer_store_refuses_open_write_and_poll() {
    let ctx = TestContext::new_empty();
    let held = reviewdb::open(ctx.data_dir()).unwrap();
    rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE))
        .unwrap()
        .pragma_update(None, "user_version", 99)
        .unwrap();

    let reopen = reviewdb::open(ctx.data_dir());
    assert_eq!(reopen.unwrap_err().code, Code::StoreNewer);

    let read = held.read(reviewdb::revision);
    assert_eq!(read.unwrap_err().code, Code::StoreNewer);

    let canonical = ctx.repo_path().canonicalize().unwrap();
    let write = submit_thread_inner(&held, &canonical, submission("refused"), 1_000);
    let err = write.unwrap_err();
    assert_eq!(err.code, Code::StoreNewer);
    assert!(
        err.message.contains("estart"),
        "the refusal must tell the user the way out is restarting, got {:?}",
        err.message,
    );

    let (ticker, driver) = reviewdb::poll::ManualTicker::new();
    let poll = reviewdb::poll::spawn_ticked(ctx.data_dir(), ticker, || {});
    assert!(
        !driver.run_cycle(),
        "the poll must stop on a refused store, not loop on the refusal",
    );
    // `run_cycle` alone is false for any missing loop, including one that never
    // spawned. Only a thread that started and then exited pins the refusal.
    assert!(
        poll.ran_and_stopped(),
        "the loop must have run and exited, not failed to start",
    );
}

// ── Milestone 2, Task 10: snapshot ref pruning at supersession ──────────────

#[test]
fn the_sweep_reclaims_superseded_pins_nothing_anchors_to() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    let mut last_oid = String::new();
    for (i, content) in ["edit 1", "edit 2", "edit 3"].iter().enumerate() {
        std::fs::write(ctx.repo_path().join("a.txt"), content).unwrap();
        last_oid = ensure_review_snapshot_inner(
            &store,
            &canonical,
            ctx.path(),
            SnapshotKind::Workdir,
            1_000 + i64::try_from(i).expect("the loop counter fits"),
        )
        .unwrap();
    }

    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();

    let refs: Vec<String> = repo
        .references_glob(&format!("{}*", trunk_review::snapshot::SNAPSHOT_REF_PREFIX))
        .unwrap()
        .filter_map(std::result::Result::ok)
        .filter_map(|r| r.name().ok().map(str::to_owned))
        .collect();

    assert_eq!(
        refs,
        vec![format!(
            "{}{}",
            trunk_review::snapshot::SNAPSHOT_REF_PREFIX,
            last_oid
        )],
        "only the current pin survives the sweep",
    );
}

/// Ruling on TRUNK-18 (2026-08-31): supersession alone must not unpin a
/// snapshot a thread still anchors to — gc would collect it and the thread's
/// inline diff would resolve `CommitGone` while the thread is still live.
#[test]
fn a_pin_survives_supersession_while_a_thread_anchors_to_it() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let anchored_oid =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    let mut anchored = submission("on uncommitted work");
    anchored.anchor = Some(Anchor {
        commit_oid: anchored_oid.clone(),
        ..diff_anchor()
    });
    submit_thread_inner(&store, &canonical, anchored, 1_000).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{anchored_oid}"))
            .is_ok(),
        "a superseded snapshot a thread still anchors to must stay pinned",
    );
}

/// The sweep scopes by repo: one database holds every repo, so a thread in one
/// repo must not keep another repo's superseded pin alive. Without the
/// `repo_path` clause in `anchored_oids` this passes on the oid alone.
#[test]
fn a_thread_in_one_repo_does_not_pin_another_repos_snapshot() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let other = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let other_canonical = other.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    // The snapshot to be superseded lives in `ctx`, and nothing in `ctx`
    // anchors to it.
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let superseded =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();

    // The only thread anchored to that oid belongs to the OTHER repo.
    let mut foreign = submission("another repo's thread, same oid");
    foreign.anchor = Some(Anchor {
        commit_oid: superseded.clone(),
        ..diff_anchor()
    });
    submit_thread_inner(&store, &other_canonical, foreign, 1_000).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{superseded}"))
            .is_err(),
        "a foreign repo's thread must not keep this repo's superseded pin alive",
    );
}

#[test]
fn the_sweep_leaves_the_untouched_kinds_pin_alone() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    // Stage the index kind's snapshot first — workdir_tree_oid swaps a
    // throwaway index into ensure_review_snapshot_inner's own repo handle,
    // but that handle is fresh per call, so ordering here is only about
    // which snapshot exists to compare the pin against, not contamination.
    std::fs::write(ctx.repo_path().join("a.txt"), "staged edit").unwrap();
    {
        let mut idx = repo.index().unwrap();
        idx.add_path(std::path::Path::new("a.txt")).unwrap();
        idx.write().unwrap();
    }
    let index_oid =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Index, 1_000)
            .unwrap();
    let workdir_oid_1 =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();

    // Supersede only the workdir kind.
    std::fs::write(ctx.repo_path().join("a.txt"), "staged edit\nmore").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{index_oid}")).is_ok(),
        "the untouched kind's current pin must survive the sweep",
    );
    assert!(
        repo.find_reference(&format!("{prefix}{workdir_oid_1}"))
            .is_err(),
        "the superseded kind's old pin must be reclaimed",
    );
}

#[test]
fn a_failed_store_write_leaves_the_old_pin_in_place() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let old_oid =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();

    // Make the store-side write of the *next* snapshot fail, simulating a
    // busy-timeout or full-disk failure between the two ref calls — SQLite
    // fires a BEFORE INSERT trigger even for the ON CONFLICT DO UPDATE path
    // `snapshots::set` uses, so this blocks both a fresh row and an update.
    store
        .write(|tx| {
            tx.execute(
                "CREATE TRIGGER fail_snapshot_write BEFORE INSERT ON repo_snapshots
                 BEGIN SELECT RAISE(ABORT, 'simulated store.write failure'); END",
                [],
            )
            .map_err(reviewdb::sqlite_error)?;
            Ok(())
        })
        .unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    let result =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001);

    assert!(
        result.is_err(),
        "the simulated store.write failure must propagate",
    );

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{old_oid}")).is_ok(),
        "a store.write failure must not leave the old pin unpinned — pruning \
         must wait until the new oid is durably recorded",
    );
}

#[test]
fn review_deletion_touches_no_refs() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let oid =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    submit_thread_inner(&store, &canonical, submission("x"), 1_000).unwrap();
    let review_id = only_review(&store, &canonical).id;

    store
        .write(|tx| reviewdb::reviews::delete(tx, &canonical, &review_id))
        .unwrap();

    let snap_ref = format!("{}{}", trunk_review::snapshot::SNAPSHOT_REF_PREFIX, oid);
    assert!(
        repo.find_reference(&snap_ref).is_ok(),
        "review deletion must not touch snapshot refs — D8 makes them repo-level pins",
    );
}

// ── Tasks 5–8: list, derived state, rename, active pointer, publish, delete ──

use trunk_review::reviewdb::Store;

fn only_review(
    store: &Store,
    canonical: &std::path::Path,
) -> trunk_review::reviewdb::reviews::Review {
    store
        .read(|c| reviewdb::reviews::list(c, canonical))
        .unwrap()
        .pop()
        .expect("expected exactly one review")
}

#[test]
fn a_rename_round_trips_through_a_restart() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let id = {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        submit_thread_inner(&store, &canonical, submission("x"), 1_000).unwrap();
        let id = only_review(&store, &canonical).id;
        store
            .write(|tx| reviewdb::reviews::rename(tx, &canonical, &id, "Auth review", 0))
            .unwrap();
        id
    };

    let reopened = reviewdb::open(ctx.data_dir()).unwrap();

    assert_eq!(only_review(&reopened, &canonical).title, "Auth review");
    assert_eq!(only_review(&reopened, &canonical).id, id);
}

#[test]
fn a_default_title_carries_the_date_it_was_opened() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit_thread_inner(&store, &canonical, submission("x"), 1_000).unwrap();

    assert_eq!(only_review(&store, &canonical).title, "Review 1970-01-01");
}

#[test]
fn gestures_land_in_the_switched_review() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, submission("into the first"), 1_000).unwrap();
    let first = only_review(&store, &canonical).id;

    let second = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("second"), 0))
        .unwrap();
    store
        .write(|tx| reviewdb::reviews::set_active(tx, &canonical, &second))
        .unwrap();
    submit_thread_inner(&store, &canonical, submission("into the second"), 1_000).unwrap();

    let threads = store
        .read(|c| reviewdb::threads::list_for_review(c, &second, Channel::Human))
        .unwrap();
    assert_eq!(
        threads.len(),
        1,
        "the gesture after the switch lands in the new review"
    );
    assert_eq!(threads[0].text, "into the second");
    assert_eq!(
        store
            .read(|c| reviewdb::threads::list_for_review(c, &first, Channel::Human))
            .unwrap()
            .len(),
        1,
        "the review switched away from keeps exactly what it had",
    );
}

#[test]
fn a_named_review_lists_its_threads_while_another_is_active() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, submission("in the first"), 1_000).unwrap();
    let first = only_review(&store, &canonical).id;
    let second = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("second"), 0))
        .unwrap();
    store
        .write(|tx| reviewdb::reviews::set_active(tx, &canonical, &second))
        .unwrap();

    let threads = list_threads_inner(&store, &canonical, Some(&first)).unwrap();

    let texts: Vec<&str> = threads.iter().map(|t| t.text.as_str()).collect();
    assert_eq!(texts, ["in the first"]);
}

#[test]
fn a_review_of_another_repo_is_not_found() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, submission("private"), 1_000).unwrap();
    let theirs = only_review(&store, &canonical).id;
    let elsewhere = canonical.join("elsewhere");

    let refused = list_threads_inner(&store, &elsewhere, Some(&theirs)).unwrap_err();

    assert_eq!(refused.code, Code::NotFound);
}

#[test]
fn a_review_counts_its_unresolved_threads() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, submission("open"), 1_000).unwrap();
    let addressed =
        submit_thread_inner(&store, &canonical, submission("addressed"), 1_000).unwrap();
    let done = submit_thread_inner(&store, &canonical, submission("done"), 1_000).unwrap();
    store
        .write(|tx| {
            reviewdb::threads::set_state(
                tx,
                &canonical,
                &addressed,
                ThreadState::Addressed,
                Channel::Agent,
                1_001,
            )?;
            reviewdb::threads::set_state(
                tx,
                &canonical,
                &done,
                ThreadState::Done,
                Channel::Human,
                1_001,
            )
        })
        .unwrap();

    let review = only_review(&store, &canonical);

    assert_eq!((review.unresolved_count, review.thread_count), (2, 3));
}

#[test]
fn a_held_thread_is_not_unresolved_until_it_is_sent() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, held("not sent yet"), 1_000).unwrap();

    let review = only_review(&store, &canonical);

    assert_eq!((review.unresolved_count, review.thread_count), (0, 1));
}

#[test]
fn publishing_keeps_threads_and_refs() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, held("keep me"), 1_000).unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
        .unwrap();
    let id = only_review(&store, &canonical).id;

    store
        .write(|tx| reviewdb::reviews::send_batch(tx, &canonical, &id, 0))
        .unwrap();

    let review = only_review(&store, &canonical);
    assert!(
        review.visible_to_agent,
        "sending hands the review to the agent"
    );
    assert_eq!(review.thread_count, 1, "publishing deletes no thread");
    assert_eq!(
        store
            .read(|c| reviewdb::threads::list_for_review(c, &id, Channel::Human))
            .unwrap()[0]
            .text,
        "keep me",
    );

    let repo = ctx.repo();
    let pins: Vec<String> = repo
        .references_glob("refs/trunk/review-snapshots/*")
        .unwrap()
        .filter_map(std::result::Result::ok)
        .filter_map(|r| r.name().ok().map(str::to_owned))
        .collect();
    assert_eq!(
        pins.len(),
        1,
        "End Review no longer clears the snapshot keepalive refs — pruning is milestone 2's",
    );
}

#[test]
fn delete_review_removes_threads_and_pointer_in_one_transaction() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, submission("doomed"), 1_000).unwrap();
    let id = only_review(&store, &canonical).id;

    store
        .write(|tx| reviewdb::reviews::delete(tx, &canonical, &id))
        .unwrap();

    assert_eq!(
        store
            .read(|c| reviewdb::reviews::list(c, &canonical))
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        store
            .read(|c| reviewdb::threads::list_for_review(c, &id, Channel::Human))
            .unwrap()
            .len(),
        0,
        "threads cascade with their review",
    );
    assert_eq!(
        store
            .read(|c| reviewdb::reviews::active(c, &canonical))
            .unwrap(),
        None,
        "the active pointer cascades too — PRAGMA foreign_keys defaults OFF, and a \
         cascade that silently does not fire leaves a dangling row",
    );
}

#[test]
fn deleting_one_review_leaves_anothers_threads_intact() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, submission("survivor"), 1_000).unwrap();
    let keeper = only_review(&store, &canonical).id;

    let doomed = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("doomed"), 0))
        .unwrap();
    store
        .write(|tx| reviewdb::reviews::set_active(tx, &canonical, &doomed))
        .unwrap();
    submit_thread_inner(&store, &canonical, submission("goes away"), 1_000).unwrap();

    store
        .write(|tx| reviewdb::reviews::delete(tx, &canonical, &doomed))
        .unwrap();

    let left = store
        .read(|c| reviewdb::reviews::list(c, &canonical))
        .unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].id, keeper);
    assert_eq!(
        store
            .read(|c| reviewdb::threads::list_for_review(c, &keeper, Channel::Human))
            .unwrap()[0]
            .text,
        "survivor",
        "an operation on one review leaves the others byte-identical",
    );
}

// ── Task 9: drafts live without a review ─────────────────────────────────────

use trunk_lib::commands::review::{get_draft_inner, save_draft_inner};

#[test]
fn a_draft_saves_with_no_review_in_existence() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    save_draft_inner(
        &store,
        &canonical,
        "half typed",
        Some(&diff_anchor()),
        false,
        1_000,
    )
    .unwrap();

    assert_eq!(
        store
            .read(|c| reviewdb::reviews::list(c, &canonical))
            .unwrap()
            .len(),
        0,
        "the draft row has no review foreign key — autosave must strand nothing",
    );
    let draft = get_draft_inner(&store, &canonical)
        .unwrap()
        .expect("a draft was saved");
    assert_eq!(draft.text, "half typed");
    assert_eq!(draft.anchor.as_ref().unwrap().start_line, 12);
}

#[test]
fn a_whole_file_draft_reads_back_as_about_the_whole_file() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let whole_file = true;
    save_draft_inner(
        &store,
        &canonical,
        "split this file",
        Some(&diff_anchor()),
        whole_file,
        1_000,
    )
    .unwrap();

    let draft = get_draft_inner(&store, &canonical).unwrap().unwrap();

    assert!(draft.whole_file);
}

#[test]
fn a_draft_survives_a_restart() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        save_draft_inner(&store, &canonical, "typing...", None, false, 1_000).unwrap();
    }

    let reopened = reviewdb::open(ctx.data_dir()).unwrap();

    assert_eq!(
        get_draft_inner(&reopened, &canonical)
            .unwrap()
            .unwrap()
            .text,
        "typing...",
        "drafts still survive a crash — that is what l02c bought and D6 keeps",
    );
}

#[test]
fn submit_creates_review_thread_and_clears_draft() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    save_draft_inner(
        &store,
        &canonical,
        "half typed",
        Some(&diff_anchor()),
        false,
        1_000,
    )
    .unwrap();

    submit_thread_inner(&store, &canonical, submission("finished"), 1_000).unwrap();

    let reviews = store
        .read(|c| reviewdb::reviews::list(c, &canonical))
        .unwrap();
    assert_eq!(reviews.len(), 1, "one transaction created the review");
    assert_eq!(reviews[0].thread_count, 1, "…and the thread");
    assert!(
        get_draft_inner(&store, &canonical).unwrap().is_none(),
        "…and cleared the draft, so the composer never reopens with stale text",
    );
}

#[test]
fn cancelled_composer_creates_nothing() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    save_draft_inner(&store, &canonical, "never sent", None, false, 1_000).unwrap();
    store
        .write(|tx| reviewdb::drafts::delete(tx, &canonical))
        .unwrap();

    assert_eq!(
        store
            .read(|c| reviewdb::reviews::list(c, &canonical))
            .unwrap()
            .len(),
        0,
        "a cancelled composer leaves no review behind — auto-creation is at submit",
    );
    assert!(get_draft_inner(&store, &canonical).unwrap().is_none());
}

// ── Task 10: the active review carries a commit set ──────────────────────────

#[test]
fn seeding_a_range_populates_the_active_reviews_commits() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, submission("x"), 1_000).unwrap();
    let id = only_review(&store, &canonical).id;

    store
        .write(|tx| {
            reviewdb::commits::seed(
                tx,
                &id,
                &[member("oid-a", "subject a"), member("oid-b", "subject b")],
            )
        })
        .unwrap();

    assert_eq!(
        store.read(|c| reviewdb::commits::list(c, &id)).unwrap(),
        vec![member("oid-a", "subject a"), member("oid-b", "subject b")],
        "the commit set is per review and keeps its seeded order",
    );
}

#[test]
fn adding_and_removing_a_commit_is_idempotent() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let id = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, None, 0))
        .unwrap();

    store
        .write(|tx| reviewdb::commits::add(tx, &id, "oid-a", "subject a"))
        .unwrap();
    store
        .write(|tx| reviewdb::commits::add(tx, &id, "oid-a", "subject a"))
        .unwrap();
    assert_eq!(
        store
            .read(|c| reviewdb::commits::list(c, &id))
            .unwrap()
            .len(),
        1
    );

    store
        .write(|tx| reviewdb::commits::remove(tx, &id, "oid-a"))
        .unwrap();
    store
        .write(|tx| reviewdb::commits::remove(tx, &id, "oid-a"))
        .unwrap();
    assert_eq!(
        store
            .read(|c| reviewdb::commits::list(c, &id))
            .unwrap()
            .len(),
        0
    );
}

#[test]
fn each_review_carries_its_own_commit_set() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let first = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("a"), 0))
        .unwrap();
    let second = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("b"), 0))
        .unwrap();

    store
        .write(|tx| reviewdb::commits::add(tx, &first, "only-in-first", "s"))
        .unwrap();

    assert_eq!(
        store
            .read(|c| reviewdb::commits::list(c, &second))
            .unwrap()
            .len(),
        0
    );
}

// ── Task 12: the v2 session JSON is neither read nor written ─────────────────

#[test]
fn a_v2_session_file_is_left_byte_identical_and_ignored() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let sessions = ctx.data_dir().join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let seeded = sessions.join("deadbeefdeadbeef.json");
    let body = br#"{"schema_version":2,"commits":[],"comments":[{"id":"old","text":"from v2","anchor":null,"cached_excerpt":null,"commit_oid":null}],"draft_comment":null}"#;
    std::fs::write(&seeded, body).unwrap();

    let store = reviewdb::open(ctx.data_dir()).unwrap();
    assert_eq!(
        store
            .read(|c| reviewdb::reviews::list(c, &canonical))
            .unwrap()
            .len(),
        0,
        "the new store starts empty on a data dir holding a populated session file",
    );

    submit_thread_inner(&store, &canonical, submission("new world"), 1_000).unwrap();
    save_draft_inner(&store, &canonical, "d", None, false, 1_000).unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
        .unwrap();

    assert_eq!(
        std::fs::read(&seeded).unwrap(),
        body.to_vec(),
        "a full store round trip must neither import nor delete the v2 file",
    );
}

// ── Task 11: copy-as-markdown for a named review, from store rows ────────────

use trunk_lib::commands::review::generate_review_doc_inner;

#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn renders_a_stored_review() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "alpha\nbeta\ngamma\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let head = ctx
        .repo()
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    for (text, excerpt) in [("first note", "alpha"), ("second note", "beta")] {
        let mut anchor = diff_anchor();
        anchor.commit_oid = head.clone();
        anchor.file_path = "a.txt".to_string();
        anchor.start_line = 1;
        anchor.end_line = 1;
        submit_thread_inner(
            &store,
            &canonical,
            SubmitThreadRequest {
                whole_file: false,
                text: text.to_string(),
                anchor: Some(anchor),
                commit_oid: None,
                content_pin: None,
                cached_excerpt: Some(excerpt.to_string()),
                clears_draft: true,
                delivery: Delivery::Hold,
            },
            1_000,
        )
        .unwrap();
    }
    let review = only_review(&store, &canonical);
    store
        .write(|tx| reviewdb::commits::add(tx, &review.id, &head, "head subject"))
        .unwrap();

    let doc = generate_review_doc_inner(
        &store,
        &canonical,
        ctx.path(),
        &review.id,
        &every_thread(&store, &review.id),
        &Environment::default(),
    )
    .unwrap();

    assert!(
        doc.contains("first note"),
        "both thread bodies must reach the doc"
    );
    assert!(
        !doc.contains("review reply"),
        "an unsent review's doc must omit the CLI instructions (criterion 11)",
    );
    assert!(doc.contains("second note"));
    assert!(
        doc.contains(&review.id),
        "the doc must name the review's short id — it is how the CLI addresses it",
    );
    assert!(
        doc.contains("## Commits"),
        "the commit set still feeds the Commits section"
    );
}

#[test]
fn a_sent_reviews_doc_teaches_the_generating_binarys_own_path_and_verbs() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, submission("sent note"), 1_000).unwrap();
    let id = only_review(&store, &canonical).id;

    let doc = generate_review_doc_inner(
        &store,
        &canonical,
        ctx.path(),
        &id,
        &every_thread(&store, &id),
        &Environment::default(),
    )
    .unwrap();

    let exe = std::env::current_exe().unwrap().display().to_string();
    assert!(doc.contains(&format!("{exe} review reply")));
}

#[test]
fn an_archived_reviews_doc_omits_the_cli_the_agent_cannot_use_on_it() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, submission("sent note"), 1_000).unwrap();
    let id = only_review(&store, &canonical).id;
    store
        .write(|tx| reviewdb::reviews::archive(tx, &canonical, &id, 2_000))
        .unwrap();

    let doc = generate_review_doc_inner(
        &store,
        &canonical,
        ctx.path(),
        &id,
        &every_thread(&store, &id),
        &Environment::default(),
    )
    .unwrap();

    assert!(doc.contains("sent note"));
    assert!(
        !doc.contains("review reply"),
        "the CLI answers an archived review's ids as missing, so its doc must not teach it",
    );
}

#[test]
fn a_review_with_no_threads_refuses_to_render() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let id = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, None, 0))
        .unwrap();

    let err = generate_review_doc_inner(
        &store,
        &canonical,
        ctx.path(),
        &id,
        &every_thread(&store, &id),
        &Environment::default(),
    )
    .unwrap_err();

    assert_eq!(err.code, Code::NoThreads);
}

#[test]
fn a_doc_holds_only_the_threads_the_panel_shows() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let shown = submit_thread_inner(&store, &canonical, submission("shown note"), 1_000).unwrap();
    submit_thread_inner(&store, &canonical, submission("filtered note"), 1_000).unwrap();
    let id = only_review(&store, &canonical).id;

    let doc = generate_review_doc_inner(
        &store,
        &canonical,
        ctx.path(),
        &id,
        &[shown],
        &Environment::default(),
    )
    .unwrap();

    assert!(doc.contains("shown note"));
    assert!(!doc.contains("filtered note"), "got: {doc}");
}

#[test]
fn a_doc_with_none_of_its_threads_shown_refuses_to_render() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, submission("filtered note"), 1_000).unwrap();
    let id = only_review(&store, &canonical).id;

    let err = generate_review_doc_inner(
        &store,
        &canonical,
        ctx.path(),
        &id,
        &[],
        &Environment::default(),
    )
    .unwrap_err();

    assert_eq!(err.code, Code::NoThreads);
}

fn every_thread(store: &Store, review_id: &str) -> Vec<String> {
    store
        .read(|c| reviewdb::threads::list_for_review(c, review_id, Channel::Human))
        .unwrap()
        .into_iter()
        .map(|t| t.id)
        .collect()
}

#[test]
fn mutating_one_review_leaves_another_doc_byte_identical() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "alpha\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, held("in the first"), 1_000).unwrap();
    let first = only_review(&store, &canonical).id;
    let before = generate_review_doc_inner(
        &store,
        &canonical,
        ctx.path(),
        &first,
        &every_thread(&store, &first),
        &Environment::default(),
    )
    .unwrap();

    let second = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("other"), 0))
        .unwrap();
    store
        .write(|tx| reviewdb::reviews::set_active(tx, &canonical, &second))
        .unwrap();
    submit_thread_inner(&store, &canonical, held("in the second"), 1_000).unwrap();
    store
        .write(|tx| reviewdb::reviews::send_batch(tx, &canonical, &second, 0))
        .unwrap();
    store
        .write(|tx| reviewdb::reviews::rename(tx, &canonical, &second, "renamed", 0))
        .unwrap();

    assert_eq!(
        generate_review_doc_inner(
            &store,
            &canonical,
            ctx.path(),
            &first,
            &every_thread(&store, &first),
            &Environment::default(),
        )
        .unwrap(),
        before,
        "any operation on one review must leave the others' printed content unchanged",
    );
}

// ── Named acceptance-criterion checks (plan §7) ──────────────────────────────

#[test]
fn lists_every_review_for_the_repo_with_state_and_title() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    // Explicit, spaced timestamps: the list orders by created_at, so a literal
    // that predates the real clock would invert the two rows.
    let first = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("First pass"), 1_000))
        .unwrap();
    store
        .write(|tx| reviewdb::reviews::set_active(tx, &canonical, &first))
        .unwrap();
    submit_thread_inner(&store, &canonical, held("in the first"), 1_000).unwrap();
    store
        .write(|tx| reviewdb::reviews::send_batch(tx, &canonical, &first, 1_000))
        .unwrap();
    let second = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("Second pass"), 2_000))
        .unwrap();

    let listed = store
        .read(|c| reviewdb::reviews::list(c, &canonical))
        .unwrap();

    assert_eq!(listed.len(), 2, "every review for the repo is listed");
    assert_eq!(listed[0].id, first);
    assert_eq!(listed[0].state, ReviewState::Open);
    assert_eq!(listed[0].thread_count, 1);
    assert_eq!(listed[1].id, second);
    assert_eq!(listed[1].state, ReviewState::Settled);
    assert_eq!(
        listed[1].title, "Second pass",
        "each row carries its own editable title and short id",
    );
}

#[test]
fn publish_leaves_the_pointer_on_the_published_review() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, held("x"), 1_000).unwrap();
    let id = only_review(&store, &canonical).id;

    store
        .write(|tx| reviewdb::reviews::send_batch(tx, &canonical, &id, 0))
        .unwrap();

    assert_eq!(
        store
            .read(|c| reviewdb::reviews::active(c, &canonical))
            .unwrap(),
        Some(id),
        "publishing does not touch the pointer — the just-published review keeps \
         receiving gestures",
    );

    submit_thread_inner(&store, &canonical, held("after publish"), 1_000).unwrap();
    assert_eq!(
        only_review(&store, &canonical).thread_count,
        2,
        "a published review keeps gaining threads",
    );
}

// ── Milestone 2, Task 2: the transition matrix ───────────────────────────────
// The matrix itself is pinned by `the_transition_matrix_is_exact` and its
// companions, unit tests beside `ThreadState::transition` in `review/src/types.rs`
// (moved with the function, TRUNK-17). What stays here is the I/O seam.

/// `set_thread_state_inner` is the UI-facing seam and always claims
/// `Channel::Human` internally (spec §2: the CLI is the only caller allowed to
/// claim `Channel::Agent`). Open -> Addressed is legal only for `Agent`, so a
/// UI-driven claim must be refused. If the hardcode is ever loosened to a
/// permissive channel, this test starts failing.
#[test]
fn set_thread_state_inner_refuses_a_ui_driven_addressed_claim() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit_thread_inner(&store, &canonical, submission("x"), 1_000).unwrap();

    let err = set_thread_state_inner(
        &store,
        &canonical,
        &thread_id,
        ThreadState::Addressed,
        1_001,
    )
    .unwrap_err();

    assert_eq!(err.code, Code::IllegalTransition);
}

fn schema_rejects(column: &str, value: &str) {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit_thread_inner(&store, &canonical, submission("x"), 1_000).unwrap();

    let err = store
        .write(|tx| {
            tx.execute(
                &format!("UPDATE threads SET {column} = '{value}' WHERE id = ?1"),
                [&thread_id],
            )
            .map_err(trunk_review::reviewdb::sqlite_error)
        })
        .unwrap_err();

    assert_eq!(err.code, Code::Store);
}

#[test]
fn the_schema_rejects_a_state_outside_the_set() {
    schema_rejects("state", "sideways");
}

#[test]
fn the_schema_rejects_a_channel_outside_the_set() {
    schema_rejects("channel", "robot");
}

#[test]
fn the_schema_rejects_a_side_outside_the_set() {
    schema_rejects("side", "Sideways");
}

// ── The derived state triple, one arm per test ───────────────────────────────

/// A review holding one sent thread, driven from `open` to `state` through a
/// real transition (never a direct `UPDATE`).
fn sent_review_with(state: ThreadState) -> (TestContext, Store, String, String) {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id =
        submit_thread_inner(&store, &canonical, submission("please fix"), 1_000).unwrap();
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

/// Marks a thread as pointing at code that is gone. The real pass needs the
/// repository to move, which is not what these tests are about.
fn mark_stale(store: &Store, thread_id: &str) {
    store
        .write(|tx| {
            tx.execute("UPDATE threads SET stale = 1 WHERE id = ?1", [thread_id])
                .map_err(reviewdb::sqlite_error)
        })
        .unwrap();
}

fn add_thread(store: &Store, review_id: &str, text: &str, delivery: Delivery) -> String {
    store
        .write(|tx| {
            reviewdb::threads::insert(
                tx,
                review_id,
                reviewdb::threads::NewThread {
                    whole_file: false,
                    text: text.to_string(),
                    anchor: None,
                    commit_oid: None,
                    content_pin: None,
                    cached_excerpt: None,
                    delivery,
                },
                1_003,
            )
        })
        .unwrap()
}

#[test]
fn a_review_with_nothing_sent_is_settled() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit_thread_inner(&store, &canonical, held("x"), 1_000).unwrap();

    assert_eq!(
        only_review(&store, &canonical).state,
        ReviewState::Settled,
        "a held thread waits on nobody until it is sent",
    );
}

#[test]
fn a_sent_open_thread_makes_the_review_open() {
    let (ctx, store, _, _) = sent_review_with(ThreadState::Open);

    let canonical = ctx.repo_path().canonicalize().unwrap();
    assert_eq!(only_review(&store, &canonical).state, ReviewState::Open);
}

#[test]
fn an_addressed_thread_keeps_the_review_open() {
    let (ctx, store, _, _) = sent_review_with(ThreadState::Addressed);

    let canonical = ctx.repo_path().canonicalize().unwrap();
    assert_eq!(
        only_review(&store, &canonical).state,
        ReviewState::Open,
        "an addressed thread still waits on the user",
    );
}

#[test]
fn a_review_with_every_thread_resolved_is_settled() {
    let (ctx, store, _, _) = sent_review_with(ThreadState::Done);

    let canonical = ctx.repo_path().canonicalize().unwrap();
    assert_eq!(
        only_review(&store, &canonical).state,
        ReviewState::Settled,
        "resolving the only open thread settles the review with no explicit gesture",
    );
}

#[test]
fn a_review_whose_every_unresolved_thread_is_stale_is_stale() {
    let (ctx, store, review_id, first) = sent_review_with(ThreadState::Open);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let second = add_thread(&store, &review_id, "and this", Delivery::Send);

    mark_stale(&store, &first);
    mark_stale(&store, &second);

    assert_eq!(only_review(&store, &canonical).state, ReviewState::Stale);
}

#[test]
fn one_fresh_unresolved_thread_keeps_a_partly_stale_review_open() {
    let (ctx, store, review_id, first) = sent_review_with(ThreadState::Open);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    add_thread(&store, &review_id, "still here", Delivery::Send);

    mark_stale(&store, &first);

    assert_eq!(only_review(&store, &canonical).state, ReviewState::Open);
}

#[test]
fn a_stale_resolved_thread_leaves_the_review_settled() {
    let (ctx, store, _, thread_id) = sent_review_with(ThreadState::Done);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    mark_stale(&store, &thread_id);

    assert_eq!(
        only_review(&store, &canonical).state,
        ReviewState::Settled,
        "staleness speaks only for threads still waiting on someone",
    );
}

#[test]
fn a_held_open_thread_leaves_a_settled_review_settled() {
    let (ctx, store, review_id, _) = sent_review_with(ThreadState::Done);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    add_thread(&store, &review_id, "not sent yet", Delivery::Hold);

    assert_eq!(
        only_review(&store, &canonical).state,
        ReviewState::Settled,
        "the state reads only what the agent was sent",
    );
}

#[test]
fn a_held_fresh_thread_leaves_a_stale_review_stale() {
    let (ctx, store, review_id, thread_id) = sent_review_with(ThreadState::Open);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    mark_stale(&store, &thread_id);

    add_thread(&store, &review_id, "not sent yet", Delivery::Hold);

    assert_eq!(only_review(&store, &canonical).state, ReviewState::Stale);
}

// ── Milestone 2, Task 4: derived settling reaches the UI ─────────────────────

#[test]
fn reopening_a_thread_makes_a_settled_review_open() {
    let (ctx, store, _, thread_id) = sent_review_with(ThreadState::Done);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    store
        .write(|tx| {
            reviewdb::threads::set_state(
                tx,
                &canonical,
                &thread_id,
                ThreadState::Open,
                Channel::Human,
                1_002,
            )
        })
        .unwrap();

    assert_eq!(
        only_review(&store, &canonical).state,
        ReviewState::Open,
        "reopening a thread in a settled review flips it back to open",
    );
}

#[test]
fn a_new_thread_in_a_settled_review_makes_it_open() {
    let (ctx, store, review_id, _) = sent_review_with(ThreadState::Done);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    assert_eq!(only_review(&store, &canonical).state, ReviewState::Settled);

    add_thread(&store, &review_id, "one more thing", Delivery::Send);

    assert_eq!(
        only_review(&store, &canonical).state,
        ReviewState::Open,
        "a new thread in a settled review makes it open again",
    );
}

#[test]
fn sending_an_all_resolved_batch_derives_settled() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit_thread_inner(&store, &canonical, held("x"), 1_000).unwrap();
    let review_id = only_review(&store, &canonical).id;

    // Resolve BEFORE sending: the review derives directly to settled the
    // moment the batch is sent, with no intermediate `open`.
    store
        .write(|tx| {
            reviewdb::threads::set_state(
                tx,
                &canonical,
                &thread_id,
                ThreadState::Done,
                Channel::Human,
                1_001,
            )
        })
        .unwrap();
    store
        .write(|tx| reviewdb::reviews::send_batch(tx, &canonical, &review_id, 1_002))
        .unwrap();

    assert_eq!(only_review(&store, &canonical).state, ReviewState::Settled);
}

// ── Milestone 2, Task 6: human text is editable anytime, agent text is not ──

#[test]
fn list_threads_reports_a_held_thread_until_its_batch_is_sent() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit_thread_inner(&store, &canonical, held("root"), 1_000).unwrap();
    let review_id = only_review(&store, &canonical).id;
    let before = list_threads_inner(&store, &canonical, None).unwrap();

    store
        .write(|tx| reviewdb::reviews::send_batch(tx, &canonical, &review_id, 1_000))
        .unwrap();

    let after = list_threads_inner(&store, &canonical, None).unwrap();
    assert!(before.iter().find(|t| t.id == thread_id).unwrap().pending);
    assert!(!after.iter().find(|t| t.id == thread_id).unwrap().pending);
}

/// The wire precomputes the human-legal moves (`ThreadState::allowed_transitions`)
/// so the UI renders entries instead of re-deriving the matrix (TRUNK-17). The
/// UI batch always claims `Channel::Human`; the CLI computes its own.
#[test]
fn list_threads_carries_the_human_allowed_transitions() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit_thread_inner(&store, &canonical, submission("root"), 1_000).unwrap();

    let open = list_threads_inner(&store, &canonical, None).unwrap();
    assert_eq!(
        open[0].allowed_transitions,
        vec![ThreadState::Done, ThreadState::Dismissed],
        "an open thread offers the two resolutions",
    );

    set_thread_state_inner(&store, &canonical, &thread_id, ThreadState::Done, 1_001).unwrap();
    let done = list_threads_inner(&store, &canonical, None).unwrap();
    assert_eq!(
        done[0].allowed_transitions,
        vec![ThreadState::Open],
        "a done thread offers only reopen",
    );
}

#[test]
fn a_published_review_still_accepts_a_reply_and_a_text_edit() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit_thread_inner(&store, &canonical, held("x"), 1_000).unwrap();
    let review_id = only_review(&store, &canonical).id;
    store
        .write(|tx| reviewdb::reviews::send_batch(tx, &canonical, &review_id, 1_000))
        .unwrap();

    let reply_id = store
        .write(|tx| {
            reviewdb::replies::add(
                tx,
                &canonical,
                &thread_id,
                "a reply",
                Channel::Human,
                Delivery::Send,
                1_001,
            )
        })
        .unwrap();
    store
        .write(|tx| reviewdb::threads::edit(tx, &canonical, &thread_id, "edited root", 1_002))
        .unwrap();
    store
        .write(|tx| reviewdb::replies::edit(tx, &canonical, &reply_id, "edited reply", 1_002))
        .unwrap();

    let threads = list_threads_inner(&store, &canonical, None).unwrap();
    let thread = threads.iter().find(|t| t.id == thread_id).unwrap();
    assert_eq!(thread.text, "edited root");
    assert_eq!(thread.replies[0].text, "edited reply");
}

#[test]
fn editing_human_text_leaves_state_untouched() {
    let (ctx, store, review_id, thread_id) = sent_review_with(ThreadState::Addressed);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    store
        .write(|tx| reviewdb::threads::edit(tx, &canonical, &thread_id, "edited", 1_002))
        .unwrap();

    let threads = store
        .read(|c| reviewdb::threads::list_for_review(c, &review_id, Channel::Human))
        .unwrap();
    assert_eq!(
        threads[0].state,
        ThreadState::Addressed,
        "a text edit never changes state",
    );
}

#[test]
fn editing_an_agent_reply_is_refused() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit_thread_inner(&store, &canonical, submission("x"), 1_000).unwrap();
    let reply_id = store
        .write(|tx| {
            reviewdb::replies::add(
                tx,
                &canonical,
                &thread_id,
                "agent reply",
                Channel::Agent,
                Delivery::Send,
                1_001,
            )
        })
        .unwrap();

    let err = store
        .write(|tx| reviewdb::replies::edit(tx, &canonical, &reply_id, "hacked", 1_002))
        .unwrap_err();

    assert_eq!(err.code, Code::NotEditable);
}

#[test]
fn editing_an_agent_thread_is_refused() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit_thread_inner(&store, &canonical, submission("x"), 1_000).unwrap();

    // A thread can only be agent-authored through a hand-edited row today (the
    // CLI, milestone 3's only agent writer, does not exist yet) — probe the
    // same refusal directly against the schema, matching the store's own
    // CHECK-rejection tests.
    store
        .write(|tx| {
            tx.execute(
                "UPDATE threads SET channel = 'agent' WHERE id = ?1",
                [&thread_id],
            )
            .map_err(trunk_review::reviewdb::sqlite_error)
        })
        .unwrap();

    let err = store
        .write(|tx| reviewdb::threads::edit(tx, &canonical, &thread_id, "hacked", 1_002))
        .unwrap_err();

    assert_eq!(err.code, Code::NotEditable);
}

// ── Deleting a comment the agent may already have read ──────────────────────

#[test]
fn deleting_a_published_thread_removes_it() {
    let (ctx, store, _, thread_id) = sent_review_with(ThreadState::Open);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    store
        .write(|tx| reviewdb::threads::delete(tx, &canonical, &thread_id))
        .unwrap();

    let review_id = only_review(&store, &canonical).id;
    let threads = store
        .read(|c| reviewdb::threads::list_for_review(c, &review_id, Channel::Human))
        .unwrap();
    assert!(threads.is_empty(), "{threads:?}");
}

#[test]
fn deleting_a_published_reply_removes_it() {
    let (ctx, store, _, thread_id) = sent_review_with(ThreadState::Open);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let reply_id = store
        .write(|tx| {
            reviewdb::replies::add(
                tx,
                &canonical,
                &thread_id,
                "a reply",
                Channel::Human,
                Delivery::Send,
                1_002,
            )
        })
        .unwrap();

    store
        .write(|tx| reviewdb::replies::delete(tx, &canonical, &reply_id))
        .unwrap();

    let replies = store
        .read(|c| {
            reviewdb::replies::list_for_threads(c, std::slice::from_ref(&thread_id), Channel::Human)
        })
        .unwrap();
    assert!(replies.get(&thread_id).is_none_or(Vec::is_empty));
}

#[test]
fn deleting_a_held_reply_removes_it() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let thread_id = submit_thread_inner(&store, &canonical, submission("x"), 1_000).unwrap();
    let reply_id = store
        .write(|tx| {
            reviewdb::replies::add(
                tx,
                &canonical,
                &thread_id,
                "a reply",
                Channel::Human,
                Delivery::Hold,
                1_001,
            )
        })
        .unwrap();

    store
        .write(|tx| reviewdb::replies::delete(tx, &canonical, &reply_id))
        .unwrap();

    let replies = store
        .read(|c| {
            reviewdb::replies::list_for_threads(c, std::slice::from_ref(&thread_id), Channel::Human)
        })
        .unwrap();
    assert!(replies.get(&thread_id).is_none_or(Vec::is_empty));
}

#[test]
fn deleting_an_unknown_reply_is_an_idempotent_no_op() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    store
        .write(|tx| reviewdb::replies::delete(tx, &canonical, "MISSING1"))
        .unwrap();
}

// ── Behaviours the deleted suites used to pin ────────────────────────────────

#[test]
fn a_thread_anchor_round_trips_every_field() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let mut anchor = diff_anchor();
    anchor.source = Source::FullFile;
    anchor.side = Side::Old;

    submit_thread_inner(
        &store,
        &canonical,
        SubmitThreadRequest {
            whole_file: false,
            text: "whole-file note".to_string(),
            anchor: Some(anchor.clone()),
            commit_oid: None,
            content_pin: None,
            cached_excerpt: Some("x".to_string()),
            clears_draft: true,
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap();

    let id = only_review(&store, &canonical).id;
    let threads = store
        .read(|c| reviewdb::threads::list_for_review(c, &id, Channel::Human))
        .unwrap();
    // Anchor derives no PartialEq, so compare the whole shape rather than the
    // one field a partial assertion would happen to cover.
    assert_eq!(
        serde_json::to_value(threads[0].anchor.as_ref().unwrap()).unwrap(),
        serde_json::to_value(&anchor).unwrap(),
    );
}

#[test]
fn editing_a_thread_targets_it_by_id() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, submission("first"), 1_000).unwrap();
    submit_thread_inner(&store, &canonical, submission("second"), 2_000).unwrap();
    let id = only_review(&store, &canonical).id;
    let target = store
        .read(|c| reviewdb::threads::list_for_review(c, &id, Channel::Human))
        .unwrap()[0]
        .id
        .clone();

    store
        .write(|tx| reviewdb::threads::edit(tx, &canonical, &target, "first (edited)", 3_000))
        .unwrap();

    let threads = store
        .read(|c| reviewdb::threads::list_for_review(c, &id, Channel::Human))
        .unwrap();
    assert_eq!(threads[0].text, "first (edited)");
    assert_eq!(threads[1].text, "second", "the other thread is untouched");
}

#[test]
fn editing_an_unknown_thread_is_not_found() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, submission("untouched"), 1_000).unwrap();

    let err = store
        .write(|tx| reviewdb::threads::edit(tx, &canonical, "no-such-id", "ignored", 2_000))
        .unwrap_err();

    assert_eq!(err.code, Code::NotFound);
    let id = only_review(&store, &canonical).id;
    assert_eq!(
        store
            .read(|c| reviewdb::threads::list_for_review(c, &id, Channel::Human))
            .unwrap()[0]
            .text,
        "untouched",
    );
}

#[test]
fn deleting_an_unknown_thread_is_an_idempotent_no_op() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, submission("survivor"), 1_000).unwrap();
    let id = only_review(&store, &canonical).id;

    store
        .write(|tx| reviewdb::threads::delete(tx, &canonical, "no-such-id"))
        .unwrap();

    assert_eq!(
        store
            .read(|c| reviewdb::threads::list_for_review(c, &id, Channel::Human))
            .unwrap()
            .len(),
        1,
    );
}

#[test]
fn threads_keep_their_insertion_order_within_one_second() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    // The same pinned timestamp for all three: ordering must not fall through to
    // the random id, which would sort them by a coin flip.
    for text in ["first", "second", "third"] {
        submit_thread_inner(&store, &canonical, submission(text), 1_000).unwrap();
    }

    let id = only_review(&store, &canonical).id;
    let texts: Vec<String> = store
        .read(|c| reviewdb::threads::list_for_review(c, &id, Channel::Human))
        .unwrap()
        .into_iter()
        .map(|t| t.text)
        .collect();
    assert_eq!(texts, vec!["first", "second", "third"]);
}

#[test]
fn reviews_keep_their_creation_order_within_one_second() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    for title in ["alpha", "beta", "gamma"] {
        store
            .write(|tx| reviewdb::reviews::create(tx, &canonical, Some(title), 1_000))
            .unwrap();
    }

    let titles: Vec<String> = store
        .read(|c| reviewdb::reviews::list(c, &canonical))
        .unwrap()
        .into_iter()
        .map(|r| r.title)
        .collect();
    assert_eq!(titles, vec!["alpha", "beta", "gamma"]);
}

#[test]
fn a_range_seed_keeps_hand_picked_commits() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let id = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, None, 1_000))
        .unwrap();
    store
        .write(|tx| reviewdb::commits::add(tx, &id, "picked", "s"))
        .unwrap();

    store
        .write(|tx| {
            reviewdb::commits::seed(tx, &id, &[member("picked", "s"), member("range1", "s")])
        })
        .unwrap();

    assert_eq!(
        store.read(|c| reviewdb::commits::list(c, &id)).unwrap(),
        vec![member("picked", "s"), member("range1", "s")],
        "a seed unions in: hand-picked commits survive and overlaps dedup",
    );
}

#[test]
fn a_repo_with_no_active_review_lists_no_threads_without_erroring() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let threads = list_threads_inner(&store, &canonical, None).unwrap();

    assert!(
        threads.is_empty(),
        "a repo with no review has no threads to show — an empty list, never an \
         error, which is what the panel's read path depends on",
    );
}

#[test]
fn switching_back_to_the_older_review_lists_its_threads_again() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, submission("in the older"), 1_000).unwrap();
    let older = only_review(&store, &canonical).id;
    let newer = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("newer"), 2_000))
        .unwrap();
    store
        .write(|tx| reviewdb::reviews::set_active(tx, &canonical, &newer))
        .unwrap();
    submit_thread_inner(&store, &canonical, submission("in the newer"), 3_000).unwrap();

    store
        .write(|tx| reviewdb::reviews::set_active(tx, &canonical, &older))
        .unwrap();

    assert_eq!(
        list_threads_inner(&store, &canonical, None)
            .unwrap()
            .iter()
            .map(|t| t.text.as_str())
            .collect::<Vec<_>>(),
        vec!["in the older"],
        "the panel body and every comment badge are built from this one list, so \
         it follows the active pointer rather than the newest review",
    );
}

#[test]
fn activating_an_empty_review_hides_the_repos_other_threads() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, submission("still in the store"), 1_000).unwrap();

    let empty = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, Some("empty"), 2_000))
        .unwrap();
    store
        .write(|tx| reviewdb::reviews::set_active(tx, &canonical, &empty))
        .unwrap();

    assert!(
        list_threads_inner(&store, &canonical, None)
            .unwrap()
            .is_empty(),
        "creating a review blanks every badge in the repo until the user switches \
         back, because badges count only the active review's threads — the \
         projection milestone 5 replaces with an all-reviews unresolved count",
    );
}

// ── The version guard on every access path (D4) ──────────────────────────────

#[test]
fn a_store_migrated_underneath_a_running_process_refuses_reads_and_writes() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    // A newer build migrates the store while this process holds it open.
    {
        let conn = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
        conn.pragma_update(None, "user_version", reviewdb::schema::CURRENT_VERSION + 1)
            .unwrap();
    }

    let read = store
        .read(|c| reviewdb::reviews::list(c, &canonical))
        .unwrap_err();
    let write = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, None, 1_000))
        .unwrap_err();

    assert_eq!(read.code, Code::StoreNewer);
    assert_eq!(write.code, Code::StoreNewer);
}

// ── Quarantine fires on corruption, and nothing else ─────────────────────────

#[test]
fn a_store_that_cannot_be_opened_reports_the_failure_instead_of_quarantining() {
    let dir = tempfile::tempdir().unwrap();
    // A directory where the database file belongs: SQLite cannot open it, but
    // nothing about it is corruption, so the store must not be renamed aside.
    std::fs::create_dir(dir.path().join(reviewdb::DB_FILE)).unwrap();

    let err = reviewdb::open(dir.path()).expect_err("opening a directory must fail");

    assert_ne!(
        err.code,
        Code::StoreCorrupt,
        "a non-corruption failure must not be classified as corruption",
    );
    assert!(
        !dir.path().join("reviews.db.corrupt").exists(),
        "a transient failure must never quarantine the user's review history",
    );
}

#[test]
fn a_commit_note_leaves_the_diff_composers_draft_alone() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    save_draft_inner(
        &store,
        &canonical,
        "half-typed line comment",
        Some(&diff_anchor()),
        false,
        1_000,
    )
    .unwrap();

    submit_thread_inner(
        &store,
        &canonical,
        SubmitThreadRequest {
            whole_file: false,
            text: "a note about the commit".to_string(),
            anchor: None,
            commit_oid: Some("deadbeef".to_string()),
            content_pin: None,
            cached_excerpt: None,
            clears_draft: false,
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap();

    assert_eq!(
        get_draft_inner(&store, &canonical).unwrap().unwrap().text,
        "half-typed line comment",
        "a commit-level note is independent of the diff composer and must not \
         discard a half-typed line comment",
    );
}

#[test]
fn a_review_id_from_another_repo_is_not_found() {
    let mine = TestContext::new_empty();
    let theirs = TestContext::new_empty();
    let my_path = mine.repo_path().canonicalize().unwrap();
    let their_path = theirs.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(mine.data_dir()).unwrap();
    submit_thread_inner(&store, &my_path, submission("mine"), 1_000).unwrap();
    let mine_id = only_review(&store, &my_path).id;

    let err = set_active_review_inner(&store, &their_path, &mine_id).unwrap_err();

    assert_eq!(
        err.code,
        Code::NotFound,
        "the repo a review belongs to is part of its address, not just a filter",
    );
}

#[test]
fn a_prefix_holding_a_sql_wildcard_matches_nothing() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, submission("x"), 1_000).unwrap();

    for wildcard in ["%", "_", "3%"] {
        assert_eq!(
            reviewdb::ids::resolve_prefix(&store, reviewdb::ids::IdKind::Review, wildcard)
                .unwrap_err(),
            reviewdb::ids::ResolveError::NotFound,
            "{wildcard:?} reaches a LIKE pattern and must not act as a wildcard",
        );
    }
}

// ── TRUNK-61: pins are reclaimed by a sweep, never pruned at supersession ────

/// The race TRUNK-61 exists to close. A submit resolves its snapshot, then
/// lands its thread in a second call; a concurrent writer superseding that
/// snapshot in between sees nothing anchored to it. Pruning at that moment
/// leaves the thread anchored to an unpinned commit, which gc then collects.
#[test]
fn a_thread_landing_during_supersession_keeps_its_pin() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let in_flight_oid =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();

    let mut late = submission("submitted before the supersession, landed after");
    late.anchor = Some(Anchor {
        commit_oid: in_flight_oid.clone(),
        ..diff_anchor()
    });
    submit_thread_inner(&store, &canonical, late, 1_002).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{in_flight_oid}"))
            .is_ok(),
        "a snapshot whose thread was still in flight must keep its pin",
    );
}

/// A snapshot handed to a caller is protected until a thread anchors to it,
/// however many times the sweep runs. The submit that asked for it may still
/// be in flight, and nothing the sweep can observe distinguishes that from an
/// abandoned snapshot.
#[test]
fn a_snapshot_that_never_carried_a_thread_survives_repeated_sweeps() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let in_flight =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();

    sweep_unanchored_pins(&store, &canonical, ctx.path(), 1_002).unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), 1_003).unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), 1_004).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{in_flight}")).is_ok(),
        "a snapshot no thread has ever named must not be reclaimed",
    );
}

/// The grace window is what stops an abandoned submit's snapshot leaking
/// forever. Past it, no submit can still be holding the oid.
#[test]
fn an_abandoned_snapshot_is_reclaimed_once_the_grace_window_passes() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let abandoned =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();

    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{abandoned}"))
            .is_err(),
        "a snapshot no submit can still hold must eventually be reclaimed",
    );
}

/// A thread landing between the two sweeps clears the mark: the pin was a
/// submit in flight, not garbage. This is the interleaving that would lose a
/// comment if one observation were enough.
#[test]
fn a_thread_landing_between_sweeps_saves_its_pin() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let in_flight =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();

    sweep_unanchored_pins(&store, &canonical, ctx.path(), 1_002).unwrap();
    let mut late = submission("landed between the two sweeps");
    late.anchor = Some(Anchor {
        commit_oid: in_flight.clone(),
        ..diff_anchor()
    });
    submit_thread_inner(&store, &canonical, late, 1_003).unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{in_flight}")).is_ok(),
        "a pin whose thread landed between sweeps must not be reclaimed",
    );
}

/// The leak TRUNK-18 left behind: deleting the review that owned the only
/// thread anchored to a pin left that pin alive forever, because nothing
/// swept.
#[test]
fn the_sweep_reclaims_a_pin_whose_review_was_deleted() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let anchored =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    let mut thread = submission("the only thread on this snapshot");
    thread.anchor = Some(Anchor {
        commit_oid: anchored.clone(),
        ..diff_anchor()
    });
    submit_thread_inner(&store, &canonical, thread, 1_000).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();

    let review_id = only_review(&store, &canonical).id;
    store
        .write(|tx| reviewdb::reviews::delete(tx, &canonical, &review_id))
        .unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{anchored}")).is_err(),
        "a pin whose review was deleted must be reclaimed",
    );
}

/// The current pins are what the next comment will anchor to, and they carry
/// no thread until someone comments, so they must never be candidates however
/// many times the sweep runs.
#[test]
fn the_sweep_never_reclaims_a_current_pin() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let current =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();

    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{current}")).is_ok(),
        "the repo's current pin must survive any number of sweeps",
    );
}

/// The end of the chain, observed rather than reasoned about: a thread that
/// lands during a supersession still renders after `git gc --prune=now`.
///
/// Every other test here asserts on refs. This one asserts on the outcome the
/// refs exist to produce — the commit surviving collection — because the whole
/// premise is that an unpinned snapshot is collected and a pinned one is not.
#[test]
fn a_thread_that_landed_during_supersession_survives_gc() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let in_flight_oid =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();

    let mut late = submission("submitted before the supersession, landed after");
    late.anchor = Some(Anchor {
        commit_oid: in_flight_oid.clone(),
        ..diff_anchor()
    });
    submit_thread_inner(&store, &canonical, late, 1_002).unwrap();

    let gc = std::process::Command::new("git")
        .args(["gc", "--prune=now", "--aggressive"])
        .current_dir(ctx.repo_path())
        .output()
        .unwrap();
    assert!(gc.status.success(), "git gc failed: {gc:?}");

    let repo = git2::Repository::open(ctx.path()).unwrap();
    let oid = git2::Oid::from_str(&in_flight_oid).unwrap();
    assert!(
        repo.find_commit(oid).is_ok(),
        "the thread's anchor commit must survive gc, or its inline diff resolves CommitGone",
    );
}

/// The sweep needs a caller or it is dead code. `sweep_once` is what
/// `list_threads` runs, and it must reclaim a pin whose thread is gone —
/// through the anchored path, not by waiting out the grace window, so the test
/// does not depend on the clock.
#[test]
fn opening_the_panel_reclaims_a_pin_whose_thread_is_gone() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let swept = trunk_lib::state::SweptRepos::default();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let stranded =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    let mut thread = submission("anchored, then deleted");
    thread.anchor = Some(Anchor {
        commit_oid: stranded.clone(),
        ..diff_anchor()
    });
    let thread_id = submit_thread_inner(&store, &canonical, thread, 1_000).unwrap();
    store
        .write(|tx| reviewdb::threads::delete(tx, &canonical, &thread_id))
        .unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();

    sweep_once(&store, &canonical, ctx.path(), &swept);

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{stranded}")).is_err(),
        "opening the panel must reclaim a pin whose thread is gone",
    );
}

/// Once per process, not once per command: sweeping on every panel read would
/// put ref I/O back on the comment gesture's path. Observed through the work it
/// does — the second call must find the repo already claimed and do nothing.
#[test]
fn the_sweep_runs_once_per_process_per_repo() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let swept = trunk_lib::state::SweptRepos::default();

    // A pin that is genuinely garbage: anchored once, then its review deleted.
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let garbage =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    let mut thread = submission("anchored, then abandoned with its review");
    thread.anchor = Some(Anchor {
        commit_oid: garbage.clone(),
        ..diff_anchor()
    });
    submit_thread_inner(&store, &canonical, thread, 1_000).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();
    let review_id = only_review(&store, &canonical).id;
    store
        .write(|tx| reviewdb::reviews::delete(tx, &canonical, &review_id))
        .unwrap();

    // The repo was already claimed, so no sweep runs and the garbage stays.
    let _ = swept.claim(&canonical);
    sweep_once(&store, &canonical, ctx.path(), &swept);
    sweep_once(&store, &canonical, ctx.path(), &swept);

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{garbage}")).is_ok(),
        "a repo already claimed this process must not be swept again",
    );
}

#[test]
fn a_submit_spanning_two_sweeps_keeps_its_pin() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let in_flight =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();

    sweep_unanchored_pins(&store, &canonical, ctx.path(), 1_002).unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), 1_003).unwrap();

    let mut late = submission("submitted before either sweep, landed after both");
    late.anchor = Some(Anchor {
        commit_oid: in_flight.clone(),
        ..diff_anchor()
    });
    submit_thread_inner(&store, &canonical, late, 2_002).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{in_flight}")).is_ok(),
        "a pin must survive any number of sweeps while a submit that resolved it is unfinished",
    );
}

/// `mark_anchored` is what turns a protected snapshot into a collectable one.
/// Without it a snapshot that carried a thread stays protected for the whole
/// grace window after the thread is gone, which is the leak the window exists
/// to bound, not to cause.
#[test]
fn a_pin_becomes_collectable_as_soon_as_its_thread_is_deleted() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let oid =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    let mut thread = submission("the only thread on this snapshot");
    thread.anchor = Some(Anchor {
        commit_oid: oid.clone(),
        ..diff_anchor()
    });
    let thread_id = submit_thread_inner(&store, &canonical, thread, 1_000).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();

    store
        .write(|tx| reviewdb::threads::delete(tx, &canonical, &thread_id))
        .unwrap();
    // Well inside the grace window: only the anchored mark can make this
    // pin collectable this soon.
    sweep_unanchored_pins(&store, &canonical, ctx.path(), 1_002).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{oid}")).is_err(),
        "a snapshot whose thread is deleted is finished with, grace window or not",
    );
}

/// Reclaiming pins is housekeeping riding on a command that has already
/// committed its own work. A sweep failure must not report that work as failed:
/// git ref locking contends with a concurrent gc or another window routinely.
#[test]
fn a_sweep_failure_does_not_fail_the_delete_that_carried_it() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit_thread_inner(&store, &canonical, submission("x"), 1_000).unwrap();
    let review_id = only_review(&store, &canonical).id;

    // A repo path the sweep cannot open is the simplest total sweep failure.
    let deleted = store.write(|tx| reviewdb::reviews::delete(tx, &canonical, &review_id));
    let swept = sweep_unanchored_pins(&store, &canonical, "/nonexistent/repo", 1_001);

    assert!(deleted.is_ok(), "the deletion itself must succeed");
    assert!(swept.is_err(), "the sweep must genuinely fail here");
    let reviews = store
        .read(|c| reviewdb::reviews::list(c, &canonical))
        .unwrap();
    assert!(
        reviews.is_empty(),
        "the review is gone, so the command must not report failure",
    );
}

/// The sweep changes nothing the panel renders, so it must not bump the store
/// revision. It runs on `list_threads`, a read: bumping there would make every
/// other window and the CLI refetch every thread on a panel open.
#[test]
fn the_sweep_does_not_bump_the_store_revision() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
        .unwrap();

    let before = store.read(reviewdb::revision).unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();
    let after = store.read(reviewdb::revision).unwrap();

    assert_eq!(before, after, "a sweep must not wake every other window");
}

/// A snapshot oid is derived from the tree, so reverting the working tree to an
/// earlier state hands out the same oid again. The design leans on a snapshot
/// that once carried a thread never being named by a new comment; this is the
/// case where that is false, and it must not let the pin go.
#[test]
fn a_snapshot_reused_after_a_revert_is_protected_again() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    // A comment on state A, later deleted: S has carried a thread and carries
    // none now, which is what makes a pin collectable.
    std::fs::write(ctx.repo_path().join("a.txt"), "state A").unwrap();
    let s =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    let mut first = submission("comment on state A");
    first.anchor = Some(Anchor {
        commit_oid: s.clone(),
        ..diff_anchor()
    });
    let first_id = submit_thread_inner(&store, &canonical, first, 1_000).unwrap();
    store
        .write(|tx| reviewdb::threads::delete(tx, &canonical, &first_id))
        .unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "state B").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();

    // The user reverts and starts a new comment. Point the store back at S
    // first: `decide_snapshot` reuses the stored prior when the tree matches,
    // which is the path a revert takes once the store has caught up. Driving it
    // this way keeps the test off the wall clock — a snapshot commit embeds a
    // timestamp, so minting the identical commit twice only collides inside one
    // second.
    std::fs::write(ctx.repo_path().join("a.txt"), "state A").unwrap();
    store
        .write(|tx| reviewdb::snapshots::set(tx, &canonical, SnapshotKind::Workdir, &s, 1_002))
        .unwrap();
    let reused =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_002)
            .unwrap();
    assert_eq!(reused, s, "a reverted tree yields the same snapshot oid");

    // Another window supersedes it and sweeps while that comment is unsent.
    std::fs::write(ctx.repo_path().join("a.txt"), "state C").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_003)
        .unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), 1_004).unwrap();

    let mut second = submission("new comment against the reused snapshot");
    second.anchor = Some(Anchor {
        commit_oid: s.clone(),
        ..diff_anchor()
    });
    submit_thread_inner(&store, &canonical, second, 1_005).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{s}")).is_ok(),
        "handing out a snapshot again must protect it again, whatever its history",
    );
}

/// An earlier, unreleased build stamped `user_version = 5` for a different
/// table. A store it migrated must still work: without a reconciling step the
/// ladder skips v5 and every snapshot write fails on a missing table.
#[test]
fn a_store_from_the_earlier_v5_is_reconciled() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();

    // Reproduce that store: a current one, wound back to exactly what the
    // earlier v5 produced — its table gone, the dead one present, no column a
    // later rung adds, stamped 5.
    reviewdb::open(ctx.data_dir()).unwrap();
    {
        let conn = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
        common::review_schema::undo_steps_after(&conn, 10);
        conn.execute_batch(
            "DROP TABLE snapshot_pins;
             CREATE TABLE unanchored_pins (
                 repo_path TEXT NOT NULL, oid TEXT NOT NULL, seen_at INTEGER NOT NULL,
                 PRIMARY KEY (repo_path, oid));
             ALTER TABLE threads DROP COLUMN pin_block;
             ALTER TABLE threads DROP COLUMN pin_ordinal;
             ALTER TABLE threads DROP COLUMN resolved_start_line;
             DROP TABLE thread_history;
             DROP TABLE minted_snapshots;
             DROP TABLE legacy_snapshot_candidates;
             PRAGMA user_version = 5;",
        )
        .unwrap();
    }

    let store = reviewdb::open(ctx.data_dir()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
        .expect("a store from the earlier v5 must still take a comment");
}

/// A submit that outlives the grace window — a machine asleep with the composer
/// open — finds its pin already reclaimed. The thread must not land on a commit
/// gc will collect: submitting restores the pin it needs.
#[test]
fn a_submit_outliving_the_grace_window_restores_its_pin() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let stale =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();

    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();

    let mut late = submission("typed before the machine slept");
    late.anchor = Some(Anchor {
        commit_oid: stale.clone(),
        ..diff_anchor()
    });
    submit_thread_into(&store, &canonical, Some(&repo), late, SWEEP_NOW + 1).unwrap();

    let gc = std::process::Command::new("git")
        .args(["gc", "--prune=now", "--aggressive"])
        .current_dir(ctx.repo_path())
        .output()
        .unwrap();
    assert!(gc.status.success(), "git gc failed: {gc:?}");

    let fresh = git2::Repository::open(ctx.path()).unwrap();
    let oid = git2::Oid::from_str(&stale).unwrap();
    assert!(
        fresh.find_commit(oid).is_ok(),
        "a late submit's anchor must survive gc, not be lost silently",
    );
}

/// The keepalive namespace names the snapshots gc must not collect. A thread
/// anchored to a commit the user wrote names no snapshot, so the submit's pin
/// repair must leave the namespace alone: a ref there for an ordinary commit
/// makes `refs/trunk/review-snapshots/` stop meaning what it says, and stops it
/// answering "was this a snapshot".
#[test]
fn submitting_against_a_real_commit_pins_nothing() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let head = repo.head().unwrap().peel_to_commit().unwrap().id();

    let mut req = submission("a note on a real commit");
    req.anchor = Some(Anchor {
        commit_oid: head.to_string(),
        ..diff_anchor()
    });
    submit_thread_into(&store, &canonical, Some(&repo), req, 1_000).unwrap();

    assert_eq!(
        pinned_snapshot_oids(&repo).unwrap(),
        Vec::<git2::Oid>::new(),
        "a commit the user wrote is not a review snapshot and must take no keepalive ref",
    );
}

/// The commit-note route reaches the same pin repair by a different field:
/// `add_commit_thread` sends `commit_oid` and no anchor, and the submit path
/// falls back to it. Gating one route and not the other leaves the namespace
/// just as polluted.
#[test]
fn a_commit_note_on_a_real_commit_pins_nothing() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let head = repo.head().unwrap().peel_to_commit().unwrap().id();

    let mut req = submission("a note on the commit itself");
    req.anchor = None;
    req.commit_oid = Some(head.to_string());
    submit_thread_into(&store, &canonical, Some(&repo), req, 1_000).unwrap();

    assert_eq!(
        pinned_snapshot_oids(&repo).unwrap(),
        Vec::<git2::Oid>::new(),
        "a commit the user wrote is not a review snapshot and must take no keepalive ref",
    );
}

/// Reclaiming a pin must drop its row too. A row left behind for a ref that is
/// gone can never be removed by anything, so the table grows without bound.
#[test]
fn reclaiming_a_pin_forgets_its_record() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let gone =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();

    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();

    let rows = store
        .read(|c| reviewdb::pins::reclaimable(c, &canonical, SWEEP_NOW))
        .unwrap();
    assert!(
        !rows.contains(&gone),
        "a reclaimed pin's record must go with it",
    );
}

/// One database holds every repo, so the sweep's record must be scoped by repo
/// like every other query over it. An unscoped read would offer another repo's
/// oids as this repo's garbage.
#[test]
fn one_repos_pin_records_do_not_leak_into_another() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let other = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let other_canonical = other.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let mine =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();

    let theirs = store
        .read(|c| reviewdb::pins::reclaimable(c, &other_canonical, SWEEP_NOW))
        .unwrap();

    assert!(
        !theirs.contains(&mine),
        "another repo's snapshot must not appear among this repo's records",
    );
}

/// The same scoping on the write side: forgetting this repo's pin must not
/// delete another repo's record of the same oid.
#[test]
fn forgetting_one_repos_pin_leaves_anothers_record_alone() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let other = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let other_canonical = other.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    // The same oid on record for two repos: snapshots are content-derived, so
    // two repos with identical trees genuinely produce one oid.
    let shared = "1111111111111111111111111111111111111111".to_string();
    store
        .write(|tx| {
            reviewdb::pins::mark_minted(tx, &canonical, &shared, 1_000)?;
            reviewdb::pins::mark_minted(tx, &other_canonical, &shared, 1_000)?;
            Ok(())
        })
        .unwrap();

    store
        .write(|tx| reviewdb::pins::forget(tx, &canonical, std::slice::from_ref(&shared)))
        .unwrap();

    let theirs = store
        .read(|c| reviewdb::pins::reclaimable(c, &other_canonical, SWEEP_NOW))
        .unwrap();
    assert!(
        theirs.contains(&shared),
        "forgetting one repo's record must leave another repo's alone",
    );
}

/// A submit whose anchor commit gc already collected still succeeds. The thread
/// is written before the pin is repaired, so failing the submit would tell the
/// user their comment was lost while it sits in the store, and invite them to
/// send it a second time.
#[test]
fn a_submit_succeeds_even_when_its_anchor_is_beyond_saving() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edit 1").unwrap();
    let stale =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edit 2").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();

    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();
    let gc = std::process::Command::new("git")
        .args(["gc", "--prune=now", "--aggressive"])
        .current_dir(ctx.repo_path())
        .output()
        .unwrap();
    assert!(gc.status.success(), "git gc failed: {gc:?}");

    let repo = git2::Repository::open(ctx.path()).unwrap();
    let mut late = submission("submitted after gc destroyed the anchor");
    late.anchor = Some(Anchor {
        commit_oid: stale,
        ..diff_anchor()
    });

    submit_thread_into(&store, &canonical, Some(&repo), late, SWEEP_NOW + 1)
        .expect("a submit must not fail because its pin could not be repaired");

    let threads = list_threads_inner(&store, &canonical, None).unwrap();
    assert_eq!(threads.len(), 1, "the comment is kept, not lost");
}

/// The two snapshot kinds are tracked in one table keyed by oid alone.
/// Superseding one kind must not offer the other kind's current pin as garbage.
#[test]
fn superseding_one_kind_does_not_expose_the_others_current_pin() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "staged and unstaged agree").unwrap();
    {
        let mut idx = repo.index().unwrap();
        idx.add_path(std::path::Path::new("a.txt")).unwrap();
        idx.write().unwrap();
    }
    let index_oid =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Index, 1_000)
            .unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
        .unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "only the workdir moves on").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{index_oid}")).is_ok(),
        "the index kind's current pin must survive the workdir kind's supersession",
    );
}

/// Marking an anchor is scoped by repo like every other query over the record.
/// Two repos with identical trees mint the same oid, so an unscoped mark would
/// flip another repo's row and make its in-flight snapshot reclaimable at once.
#[test]
fn anchoring_in_one_repo_does_not_mark_anothers_snapshot() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let other = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let other_canonical = other.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    // The same oid on record for both repos, neither anchored yet.
    let shared = "2222222222222222222222222222222222222222".to_string();
    store
        .write(|tx| {
            reviewdb::pins::mark_minted(tx, &canonical, &shared, 1_000)?;
            reviewdb::pins::mark_minted(tx, &other_canonical, &shared, 1_000)?;
            Ok(())
        })
        .unwrap();

    store
        .write(|tx| {
            reviewdb::pins::mark_anchored(tx, &canonical, &shared, 1_001)?;
            Ok(())
        })
        .unwrap();

    // Inside the grace window, only an anchored row is reclaimable.
    let theirs = store
        .read(|c| reviewdb::pins::reclaimable(c, &other_canonical, 1_002))
        .unwrap();
    assert!(
        !theirs.contains(&shared),
        "anchoring in one repo must not make another repo's snapshot reclaimable",
    );
}

// ── TRUNK-64: reconciling the pin record against the refs on disk ────────────

/// Every ref under the snapshot prefix, as git sees it.
fn pin_refs(repo: &git2::Repository) -> Vec<String> {
    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    repo.references_glob(&format!("{prefix}*"))
        .unwrap()
        .names()
        .filter_map(|n| n.ok().map(|n| n.trim_start_matches(prefix).to_owned()))
        .collect()
}

/// A pin minted before the record existed has no row, so the sweep has no
/// grounds to reclaim it and would otherwise keep it forever. Every pin in a
/// store that predates this feature is in that state.
#[test]
fn a_pin_with_no_record_is_eventually_reclaimed() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    // A pin exactly as an older build left it: a ref, and no row.
    std::fs::write(ctx.repo_path().join("a.txt"), "legacy").unwrap();
    let legacy =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "current").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();
    store
        .write(|tx| pins_forget_one(tx, &canonical, &legacy))
        .unwrap();

    // Adopting it must not delete it on sight: an unknown ref is not proof of
    // garbage, which is the assumption that caused the original defect.
    sweep_unanchored_pins(&store, &canonical, ctx.path(), 1_002).unwrap();
    assert!(
        pin_refs(&repo).contains(&legacy),
        "an unknown pin must be adopted, not deleted on sight",
    );

    // Once adopted it ages out like any other never-anchored snapshot.
    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();
    assert!(
        !pin_refs(&repo).contains(&legacy),
        "an adopted pin must age out like any other",
    );
}

fn pins_forget_one(
    tx: &rusqlite::Transaction,
    canonical: &std::path::Path,
    oid: &str,
) -> Result<(), trunk_git::error::TrunkError> {
    reviewdb::pins::forget(tx, canonical, std::slice::from_ref(&oid.to_string()))
}

/// A row whose ref is gone — removed by a manual gc, another tool, or a sweep
/// whose deletion never ran — describes a pin that no longer exists. Nothing
/// else would ever remove it.
#[test]
fn a_record_with_no_ref_is_dropped() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let oid =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();

    // Someone else removes the ref, leaving the row behind.
    trunk_review::snapshot::prune_snapshot_ref(&repo, git2::Oid::from_str(&oid).unwrap()).unwrap();

    sweep_unanchored_pins(&store, &canonical, ctx.path(), 1_001).unwrap();

    let still_recorded = store
        .read(|c| reviewdb::pins::recorded(c, &canonical, &oid))
        .unwrap();
    assert!(
        !still_recorded,
        "a record for a ref that is gone must be dropped",
    );
}

/// Reconciliation adopts unknown refs, so it must not adopt one into being
/// reclaimed: a pin a thread anchors to stays, whatever the record said.
#[test]
fn reconciliation_never_reclaims_an_anchored_pin() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "commented").unwrap();
    let anchored =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    let mut thread = submission("a live comment");
    thread.anchor = Some(Anchor {
        commit_oid: anchored.clone(),
        ..diff_anchor()
    });
    submit_thread_inner(&store, &canonical, thread, 1_000).unwrap();

    // Wipe the record, so reconciliation meets this pin as an unknown one.
    store
        .write(|tx| pins_forget_one(tx, &canonical, &anchored))
        .unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "moved on").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();

    assert!(
        pin_refs(&repo).contains(&anchored),
        "a pin a thread anchors to must survive reconciliation and the sweep",
    );
}

/// The same for the repo's current snapshots, which carry no thread until
/// someone comments and must never be adopted into garbage.
#[test]
fn reconciliation_never_reclaims_a_current_pin() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let current =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();

    store
        .write(|tx| pins_forget_one(tx, &canonical, &current))
        .unwrap();

    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();

    assert!(
        pin_refs(&repo).contains(&current),
        "the repo's current pin must survive reconciliation and the sweep",
    );
}

/// A ref that will not delete — locked by a concurrent gc, or a permission
/// problem — must not strand the rest of the batch. Those would keep their refs
/// with no record, needing another reconciliation pass to be seen again.
#[test]
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn one_undeletable_ref_does_not_strand_the_rest_of_the_batch() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    // Three superseded pins, none anchored: all three are garbage.
    let mut garbage = Vec::new();
    for (i, content) in ["one", "two", "three"].iter().enumerate() {
        std::fs::write(ctx.repo_path().join("a.txt"), content).unwrap();
        garbage.push(
            ensure_review_snapshot_inner(
                &store,
                &canonical,
                ctx.path(),
                SnapshotKind::Workdir,
                1_000 + i64::try_from(i).expect("the loop counter fits"),
            )
            .unwrap(),
        );
    }
    std::fs::write(ctx.repo_path().join("a.txt"), "current").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_003)
        .unwrap();

    // Pack the refs, then make the loose-ref directory unwritable: deleting a
    // packed ref rewrites packed-refs and needs a lock file in that directory,
    // so every deletion in this batch fails.
    std::process::Command::new("git")
        .args(["pack-refs", "--all"])
        .current_dir(ctx.repo_path())
        .output()
        .unwrap();
    let refs_dir = ctx.repo_path().join(".git");
    let original = std::fs::metadata(&refs_dir).unwrap().permissions();
    let mut locked = original.clone();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        locked.set_mode(0o500);
    }
    std::fs::set_permissions(&refs_dir, locked).unwrap();

    let swept = sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW);

    std::fs::set_permissions(&refs_dir, original).unwrap();

    assert!(
        swept.is_ok(),
        "a batch of failing deletions must not fail the sweep: {swept:?}",
    );
    for oid in &garbage {
        assert!(
            pin_refs(&repo).contains(oid),
            "every ref survives when none could be deleted",
        );
    }

    // With the directory writable again, the next sweep clears all three: none
    // was stranded without a record.
    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();
    for oid in &garbage {
        assert!(
            !pin_refs(&repo).contains(oid),
            "a later sweep must reclaim what an earlier one could not",
        );
    }
}

/// The refs are walked before the reconciling transaction opens, so a snapshot
/// minted in between has a live ref that the walk never saw. Its row must not
/// be dropped as though the ref were gone: the record would then lie about a
/// pin an in-flight submit is holding.
#[test]
fn reconciliation_keeps_the_row_of_a_ref_minted_after_the_walk() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    // A row minted at the same instant the sweep reconciles, for an oid the
    // sweep's own ref walk did not return.
    let unseen = "3333333333333333333333333333333333333333".to_string();
    store
        .write(|tx| reviewdb::pins::mark_minted(tx, &canonical, &unseen, 5_000))
        .unwrap();

    let empty: Vec<String> = Vec::new();
    store
        .write(|tx| reviewdb::pins::reconcile(tx, &canonical, &empty, 5_000))
        .unwrap();

    let survived = store
        .read(|c| reviewdb::pins::recorded(c, &canonical, &unseen))
        .unwrap();
    assert!(
        survived,
        "a row minted after the ref walk must outlive reconciliation",
    );
}

// The sweep decides and deletes in one transaction, so there is no window for a
// concurrent write to fall into. These pin the properties the window's guards
// used to protect, stated as what the sweep must never reclaim.

/// A snapshot a thread anchors to is never reclaimed, however stale its record.
#[test]
fn the_sweep_never_reclaims_an_anchored_snapshot() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "commented").unwrap();
    let anchored =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    let mut thread = submission("a live comment");
    thread.anchor = Some(Anchor {
        commit_oid: anchored.clone(),
        ..diff_anchor()
    });
    submit_thread_inner(&store, &canonical, thread, 1_000).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "moved on").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();

    let gc = std::process::Command::new("git")
        .args(["gc", "--prune=now", "--aggressive"])
        .current_dir(ctx.repo_path())
        .output()
        .unwrap();
    assert!(gc.status.success(), "git gc failed: {gc:?}");

    let fresh = git2::Repository::open(ctx.path()).unwrap();
    assert!(
        fresh
            .find_commit(git2::Oid::from_str(&anchored).unwrap())
            .is_ok(),
        "a live comment's anchor commit must survive the sweep and gc",
    );
    let _ = &repo;
}

/// A snapshot handed out again is protected again, whatever it was before. This
/// is the revert case: snapshot oids come from the tree, so undoing an edit
/// hands out the same oid a second time.
#[test]
fn a_snapshot_handed_out_again_is_not_reclaimed() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    // S carried a thread that is now deleted: without a regrant it is garbage.
    std::fs::write(ctx.repo_path().join("a.txt"), "state A").unwrap();
    let s =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    let mut first = submission("comment on state A");
    first.anchor = Some(Anchor {
        commit_oid: s.clone(),
        ..diff_anchor()
    });
    let first_id = submit_thread_inner(&store, &canonical, first, 1_000).unwrap();
    store
        .write(|tx| reviewdb::threads::delete(tx, &canonical, &first_id))
        .unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "state B").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();

    // The user reverts: a composer is handed S again, so it is live once more.
    std::fs::write(ctx.repo_path().join("a.txt"), "state A").unwrap();
    let again =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_002)
            .unwrap();
    assert_eq!(again, s, "the reverted tree hands out the same oid");

    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();

    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    assert!(
        repo.find_reference(&format!("{prefix}{s}")).is_ok(),
        "a snapshot handed out again must be protected again",
    );
}

/// A stress check, not a proof. What makes a mint safe against the sweep is
/// that the sweep holds the store lock across its git work, so the two cannot
/// interleave at all — a property of the structure, not of any guard. This
/// drives them against each other anyway, because a structural claim that is
/// never exercised is a claim nobody has tried to break.
#[test]
fn a_snapshot_handed_out_under_a_concurrent_sweep_is_pinned() {
    use std::sync::Arc;

    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = Arc::new(ctx.repo_path().canonicalize().unwrap());
    let store = Arc::new(reviewdb::open(ctx.data_dir()).unwrap());
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "state A").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
        .unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "state B").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();

    let path = ctx.path().to_string();
    let sweeper = {
        let store = Arc::clone(&store);
        let canonical = Arc::clone(&canonical);
        std::thread::spawn(move || {
            for _ in 0..40 {
                sweep_unanchored_pins(&store, &canonical, &path, SWEEP_NOW).unwrap();
            }
        })
    };

    // Never assert WHICH oid comes back: identity across a revert is the
    // sibling test's property. The property here is that whatever is handed
    // out is pinned when it is handed out.
    let repo_path = ctx.repo_path().to_path_buf();
    let prefix = trunk_review::snapshot::SNAPSHOT_REF_PREFIX;
    for i in 0..40 {
        let content = if i % 2 == 0 { "state A" } else { "state B" };
        std::fs::write(repo_path.join("a.txt"), content).unwrap();
        let handed = ensure_review_snapshot_inner(
            &store,
            &canonical,
            ctx.path(),
            SnapshotKind::Workdir,
            1_002 + i,
        )
        .unwrap();

        assert!(
            repo.find_reference(&format!("{prefix}{handed}")).is_ok(),
            "a snapshot handed to a composer must be pinned, sweeper or not",
        );
    }

    sweeper.join().unwrap();
}

/// The sweep and a mint both touch git and the store. Making only the sweep
/// atomic left the mint's own gap: it pinned the ref, then wrote the row, and a
/// sweep landing between saw a snapshot it could call garbage while a composer
/// already held it. Both writers must move the two stores together.
#[test]
fn a_mint_and_a_sweep_cannot_interleave() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    // S carried a thread that is now gone, so it is reclaimable without waiting
    // out the grace window — the case the grace window does not cover.
    std::fs::write(ctx.repo_path().join("a.txt"), "state A").unwrap();
    let s =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    let mut first = submission("comment on state A");
    first.anchor = Some(Anchor {
        commit_oid: s,
        ..diff_anchor()
    });
    let first_id = submit_thread_inner(&store, &canonical, first, 1_000).unwrap();
    store
        .write(|tx| reviewdb::threads::delete(tx, &canonical, &first_id))
        .unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "state B").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_001)
        .unwrap();

    // The user reverts: the composer is handed S again. A sweep running at any
    // point around this must not be able to see S unpinned-but-unrecorded.
    std::fs::write(ctx.repo_path().join("a.txt"), "state A").unwrap();
    let handed =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_002)
            .unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();

    let mut late = submission("the comment the composer was holding");
    late.anchor = Some(Anchor {
        commit_oid: handed.clone(),
        ..diff_anchor()
    });
    submit_thread_inner(&store, &canonical, late, SWEEP_NOW).unwrap();

    let gc = std::process::Command::new("git")
        .args(["gc", "--prune=now", "--aggressive"])
        .current_dir(ctx.repo_path())
        .output()
        .unwrap();
    assert!(gc.status.success(), "git gc failed: {gc:?}");

    let fresh = git2::Repository::open(ctx.path()).unwrap();
    assert!(
        fresh
            .find_commit(git2::Oid::from_str(&handed).unwrap())
            .is_ok(),
        "a snapshot handed to a composer must survive a sweep and gc",
    );
}

/// An unreleased commit numbered this same cleanup 8. A dev store that ran it
/// has exactly the schema v7 produces, so the version is the only thing wrong.
/// Refusing it would tell the user to restart, which never helps.
#[test]
fn a_store_from_the_unreleased_v8_is_accepted() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();

    reviewdb::open(ctx.data_dir()).unwrap();
    {
        let conn = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
        common::review_schema::undo_steps_after(&conn, 10);
        conn.execute_batch(
            "CREATE TABLE pin_seq (repo_path TEXT PRIMARY KEY, next INTEGER NOT NULL);
             DROP TABLE thread_history;
             DROP TABLE minted_snapshots;
             DROP TABLE legacy_snapshot_candidates;
             PRAGMA user_version = 8;",
        )
        .unwrap();
    }

    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, submission("still works"), 1_000).unwrap();

    let threads = list_threads_inner(&store, &canonical, None).unwrap();
    assert_eq!(threads.len(), 1, "a v8 dev store must still take a comment");
}

/// The renumber is for that one known shape only. A store stamped 8 by anything
/// else — a future build — is still refused, untouched.
#[test]
fn a_store_newer_than_the_current_version_is_still_refused() {
    let ctx = TestContext::new_empty();

    reviewdb::open(ctx.data_dir()).unwrap();
    {
        let conn = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
        conn.execute_batch(&format!(
            "PRAGMA user_version = {};",
            reviewdb::schema::CURRENT_VERSION + 1
        ))
        .unwrap();
    }

    let err = reviewdb::open(ctx.data_dir()).unwrap_err();
    assert_eq!(
        err.code,
        Code::StoreNewer,
        "a truly newer store must be refused"
    );

    let conn = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
    let version: i64 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(
        version,
        reviewdb::schema::CURRENT_VERSION + 1,
        "a refused store must be left untouched"
    );
}

/// A store the unreleased build stamped 8 carries v7's schema, not v8's. Once
/// this build's own v8 exists, the version alone can no longer tell the two
/// apart, so the ladder asks the schema instead: a store stamped 8 with none of
/// v8's columns is demoted to 7 and migrated properly.
///
/// Without this the store is read as fully migrated and every current-file
/// write fails against a column that is not there.
#[test]
fn a_store_stamped_eight_without_the_pin_columns_is_migrated() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();

    reviewdb::open(ctx.data_dir()).unwrap();
    {
        let conn = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
        common::review_schema::undo_steps_after(&conn, 10);
        conn.execute_batch(
            "ALTER TABLE threads DROP COLUMN pin_block;
             ALTER TABLE threads DROP COLUMN pin_ordinal;
             ALTER TABLE threads DROP COLUMN resolved_start_line;
             DROP TABLE thread_history;
             DROP TABLE minted_snapshots;
             DROP TABLE legacy_snapshot_candidates;
             PRAGMA user_version = 8;",
        )
        .unwrap();
    }

    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, submission("still works"), 1_000).unwrap();

    let has_pin_block: bool = store
        .read(|conn| {
            conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('threads')
                 WHERE name = 'pin_block')",
                [],
                |row| row.get(0),
            )
            .map_err(|e| trunk_git::error::TrunkError::new(Code::Store, e.to_string()))
        })
        .unwrap();
    assert!(
        has_pin_block,
        "a store stamped 8 by the unreleased build must be brought up to a real v8, \
         or every current-file write fails against a column that is not there",
    );
}

/// Adoption stamps the current time, which is what makes an unknown pin age out
/// through the grace window instead of being deleted on sight. Written with a
/// realistic clock: at `1_000`-scale constants the grace subtraction goes
/// negative and any mint time passes, so the assertion proves nothing.
#[test]
fn an_adopted_pin_is_stamped_with_the_time_it_was_adopted() {
    const NOW: i64 = 1_756_000_000;

    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "legacy").unwrap();
    let legacy =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, NOW)
            .unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "current").unwrap();
    ensure_review_snapshot_inner(
        &store,
        &canonical,
        ctx.path(),
        SnapshotKind::Workdir,
        NOW + 1,
    )
    .unwrap();
    store
        .write(|tx| reviewdb::pins::forget(tx, &canonical, std::slice::from_ref(&legacy)))
        .unwrap();

    sweep_unanchored_pins(&store, &canonical, ctx.path(), NOW + 2).unwrap();

    assert!(
        pin_refs(&repo).contains(&legacy),
        "an adopted pin must be stamped now, not with a time already past grace",
    );
}

/// Reconciliation runs before the decision reads so the decision sees the
/// record as it stands, not as it stood before the refs were walked. The half
/// that matters is dropping vanished rows: a row for a ref that is gone must
/// not still be offered to the decision as a live pin.
#[test]
fn the_decision_sees_the_reconciled_record() {
    const NOW: i64 = 1_756_000_000;

    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "gone").unwrap();
    let vanished =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, NOW)
            .unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "current").unwrap();
    ensure_review_snapshot_inner(
        &store,
        &canonical,
        ctx.path(),
        SnapshotKind::Workdir,
        NOW + 1,
    )
    .unwrap();

    // Something else removed the ref, leaving the row behind.
    trunk_review::snapshot::prune_snapshot_ref(&repo, git2::Oid::from_str(&vanished).unwrap())
        .unwrap();

    let reclaimed = sweep_unanchored_pins(&store, &canonical, ctx.path(), NOW + 100_000).unwrap();

    assert_eq!(
        reclaimed, 0,
        "a row whose ref is already gone must be dropped by reconciliation, not counted as reclaimed work",
    );
    assert!(
        !store
            .read(|c| reviewdb::pins::recorded(c, &canonical, &vanished))
            .unwrap(),
        "the vanished row must be gone",
    );
}

/// A repo with an edited `a.txt`, a workdir snapshot of that edit, and a thread
/// anchored to the snapshot. Returns the context, the store and the snapshot
/// oid, which is what the staleness tests then move the repo away from.
fn a_thread_on_a_workdir_snapshot(
    text: &str,
) -> (common::context::TestContext, reviewdb::Store, String) {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let snapshot =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();

    let repo = git2::Repository::open(ctx.path()).unwrap();
    let mut request = submission(text);
    request.anchor = Some(Anchor {
        commit_oid: snapshot.clone(),
        file_path: "a.txt".to_string(),
        source: Source::Diff,
        side: Side::New,
        start_line: 1,
        end_line: 1,
    });
    submit_thread_into(&store, &canonical, Some(&repo), request, 1_000).unwrap();

    (ctx, store, snapshot)
}

fn a_thread_on_an_index_snapshot(text: &str) -> (common::context::TestContext, reviewdb::Store) {
    let ctx = TestContext::builder()
        .with_file("a.txt", "committed")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "staged").unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new("a.txt")).unwrap();
    index.write().unwrap();
    drop(index);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let snapshot =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Index, 1_000)
            .unwrap();
    let mut request = submission(text);
    request.anchor = Some(Anchor {
        commit_oid: snapshot,
        file_path: "a.txt".to_string(),
        source: Source::Diff,
        side: Side::New,
        start_line: 1,
        end_line: 1,
    });
    submit_thread_into(&store, &canonical, Some(&repo), request, 1_000).unwrap();

    (ctx, store)
}

#[test]
fn empty_review_recomputation_leaves_the_repository_untouched() {
    let ctx = TestContext::builder()
        .with_file("tracked.txt", "tracked")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("untracked.txt"), "untracked").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let before = repository_manifest(ctx.repo_path());

    let first = recompute_staleness(&store, &canonical, ctx.path()).unwrap();
    let second = recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert_eq!((first, second), (0, 0));
    assert_eq!(repository_manifest(ctx.repo_path()), before);
}

/// The production sequence exactly: the app advances `repo_snapshots` only when
/// a comment is submitted, so the recompute must decide against the repository
/// as it stands rather than against that pointer.
#[test]
fn a_thread_on_a_superseded_snapshot_goes_stale_when_the_file_changes() {
    let (ctx, store, _) = a_thread_on_a_workdir_snapshot("this line is wrong");
    let canonical = ctx.repo_path().canonicalize().unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edited again").unwrap();
    let changed = recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert_eq!(changed, 1, "the superseded thread must change value");
    assert!(
        only_thread(&store, &canonical).stale,
        "a comment on working-tree code the user has since edited is stale, and no \
         gesture advanced the stored snapshot pointer in between",
    );
}

#[test]
fn a_thread_on_the_current_snapshot_stays_fresh() {
    let (ctx, store, _) = a_thread_on_a_workdir_snapshot("still true");
    let canonical = ctx.repo_path().canonicalize().unwrap();

    let changed = recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert_eq!(
        changed, 0,
        "an unchanged repo gives the poll nothing to hear"
    );
    assert!(!only_thread(&store, &canonical).stale);
}

#[test]
fn unchanged_snapshot_recomputation_leaves_the_repository_untouched() {
    let (ctx, store, _) = a_thread_on_a_workdir_snapshot("still true");
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let before = repository_manifest(ctx.repo_path());

    let first = recompute_staleness(&store, &canonical, ctx.path()).unwrap();
    let second = recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert_eq!((first, second), (0, 0));
    assert_eq!(repository_manifest(ctx.repo_path()), before);
}

#[test]
fn a_matching_staged_index_keeps_a_snapshot_fresh_while_the_worktree_differs() {
    let (ctx, store) = a_thread_on_an_index_snapshot("still staged");
    let canonical = ctx.repo_path().canonicalize().unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "worktree").unwrap();
    let before = repository_manifest(ctx.repo_path());

    let changed = recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert_eq!(changed, 0);
    assert!(!only_thread(&store, &canonical).stale);
    assert_eq!(repository_manifest(ctx.repo_path()), before);
}

#[test]
fn a_staged_snapshot_goes_stale_when_neither_index_nor_worktree_matches() {
    let (ctx, store) = a_thread_on_an_index_snapshot("no longer staged");
    let canonical = ctx.repo_path().canonicalize().unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "new index").unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new("a.txt")).unwrap();
    index.write().unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "worktree").unwrap();
    let before = repository_manifest(ctx.repo_path());

    let changed = recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert_eq!(changed, 1);
    assert!(only_thread(&store, &canonical).stale);
    assert_eq!(repository_manifest(ctx.repo_path()), before);
}

#[test]
fn reverting_worktree_content_clears_a_snapshot_stale_marker_without_writing_the_repository() {
    let (ctx, store, _) = a_thread_on_a_workdir_snapshot("watch this");
    let canonical = ctx.repo_path().canonicalize().unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "changed").unwrap();
    let changed_manifest = repository_manifest(ctx.repo_path());

    let raised = recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert_eq!(raised, 1);
    assert!(only_thread(&store, &canonical).stale);
    assert_eq!(repository_manifest(ctx.repo_path()), changed_manifest);

    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let reverted_manifest = repository_manifest(ctx.repo_path());

    let cleared = recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert_eq!(cleared, 1);
    assert!(!only_thread(&store, &canonical).stale);
    assert_eq!(repository_manifest(ctx.repo_path()), reverted_manifest);
}

#[test]
fn a_commit_diff_thread_survives_a_staleness_pass() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let head = repo
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string();
    let mut request = submission("about the commit");
    request.anchor = Some(Anchor {
        commit_oid: head,
        file_path: "a.txt".to_string(),
        source: Source::Diff,
        side: Side::New,
        start_line: 1,
        end_line: 1,
    });
    submit_thread_into(&store, &canonical, Some(&repo), request, 1_000).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 2_000)
        .unwrap();

    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert!(
        !only_thread(&store, &canonical).stale,
        "an oid this repo never pinned as a snapshot is a real commit, and a commit-diff \
         thread never goes stale however far the working tree moves",
    );
}

/// A request for a one-line diff thread on `a.txt` as `oid` holds it.
fn a_diff_thread_on(oid: &str) -> SubmitThreadRequest {
    let mut request = submission("about the fetched commit");
    request.anchor = Some(Anchor {
        commit_oid: oid.to_string(),
        file_path: "a.txt".to_string(),
        source: Source::Diff,
        side: Side::New,
        start_line: 1,
        end_line: 1,
    });

    request
}

/// Git lets a commit claim any author, so the author a snapshot carries proves
/// nothing about who minted it. A comment on a fetched commit is a commit-diff
/// thread, and a commit-diff thread never goes stale (TRUNK-193).
#[test]
fn a_commit_claiming_the_snapshot_author_never_goes_stale() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let impostor = common::snapshots::a_commit_impersonating_a_snapshot(&ctx);
    submit_thread_into(
        &store,
        &canonical,
        Some(&repo),
        a_diff_thread_on(&impostor),
        1_000,
    )
    .unwrap();

    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert!(
        !only_thread(&store, &canonical).stale,
        "a commit Trunk never minted is a real commit whatever author it claims",
    );
}

/// The keepalive namespace holds what Trunk minted. A fetched commit claiming
/// the snapshot author must not get a ref there by being commented on.
#[test]
fn commenting_on_a_commit_claiming_the_snapshot_author_pins_nothing() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let impostor = common::snapshots::a_commit_impersonating_a_snapshot(&ctx);

    submit_thread_into(
        &store,
        &canonical,
        Some(&repo),
        a_diff_thread_on(&impostor),
        1_000,
    )
    .unwrap();

    assert_eq!(
        pinned_snapshot_oids(&repo).unwrap(),
        Vec::<git2::Oid>::new(),
        "a commit Trunk never minted takes no keepalive ref, whatever author it claims",
    );
}

/// A ref can land in the keepalive namespace without Trunk minting anything: a
/// mirror clone or a `+refs/*:refs/*` fetch puts one there, and the sweep adopts
/// every ref it finds. Adopting a pin must not make its commit a snapshot.
#[test]
fn a_commit_under_a_keepalive_ref_trunk_never_minted_never_goes_stale() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let impostor = common::snapshots::a_commit_impersonating_a_snapshot(&ctx);
    trunk_review::snapshot::keep_snapshot_ref(&repo, git2::Oid::from_str(&impostor).unwrap())
        .unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();
    assert!(
        store
            .read(|c| reviewdb::pins::recorded(c, &canonical, &impostor))
            .unwrap(),
        "the sweep must adopt the planted ref, or this test exercises nothing",
    );
    submit_thread_inner(&store, &canonical, a_diff_thread_on(&impostor), SWEEP_NOW).unwrap();

    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert!(
        !only_thread(&store, &canonical).stale,
        "a ref someone else put in the keepalive namespace is not Trunk's mint record",
    );
}

/// Wind a store back to what a v8 build left: no mint record at all, and no
/// thread history.
fn wind_back_to_v8(ctx: &TestContext) {
    let conn = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
    common::review_schema::undo_steps_after(&conn, 10);
    conn.execute_batch(
        "DROP TABLE thread_history;
         DROP TABLE minted_snapshots;
         DROP TABLE legacy_snapshot_candidates;
         PRAGMA user_version = 8;",
    )
    .unwrap();
}

/// Close `store`, wind it back to v8, and open it again, which runs the v9
/// migration over whatever the v8 store held.
fn upgraded_from_v8(ctx: &TestContext, store: reviewdb::Store) -> reviewdb::Store {
    drop(store);
    wind_back_to_v8(ctx);
    reviewdb::open(ctx.data_dir()).unwrap()
}

/// A v8 build minted snapshots without recording them. A thread on one of
/// them must keep going stale after the upgrade, or the upgrade would tell its
/// reader that superseded code is current.
#[test]
fn a_thread_on_a_snapshot_minted_before_the_mint_record_still_goes_stale() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let legacy = trunk_review::snapshot::snapshot_working_tree(&repo)
        .unwrap()
        .to_string();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, a_diff_thread_on(&legacy), 1_000).unwrap();
    let store = upgraded_from_v8(&ctx, store);

    std::fs::write(ctx.repo_path().join("a.txt"), "edited again").unwrap();
    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert!(
        only_thread(&store, &canonical).stale,
        "a thread on a snapshot from before the upgrade still describes superseded code",
    );
}

/// A draft outlives a restart, so it can carry a pre-upgrade snapshot into a
/// thread submitted after the upgrade.
#[test]
fn a_draft_on_a_snapshot_minted_before_the_mint_record_goes_stale_once_submitted() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let legacy = trunk_review::snapshot::snapshot_working_tree(&repo)
        .unwrap()
        .to_string();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let drafted = a_diff_thread_on(&legacy);
    save_draft_inner(
        &store,
        &canonical,
        "half typed",
        drafted.anchor.as_ref(),
        false,
        1_000,
    )
    .unwrap();
    let store = upgraded_from_v8(&ctx, store);
    submit_thread_inner(&store, &canonical, drafted, 2_000).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edited again").unwrap();
    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert!(
        only_thread(&store, &canonical).stale,
        "a draft written before the upgrade still names a snapshot",
    );
}

/// Freezing every anchor a store held at the upgrade freezes real commits too,
/// and those are most of them. The author still tells them apart. The thread
/// anchors to HEAD's parent, whose tree the index no longer matches: on HEAD a
/// snapshot would read current anyway, and the test could not tell a real
/// commit from one taken for a snapshot.
#[test]
fn a_thread_on_a_real_commit_from_before_the_mint_record_never_goes_stale() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .with_file("a.txt", "two")
        .with_commit("c2")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let parent = repo
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .parent_id(0)
        .unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(
        &store,
        &canonical,
        a_diff_thread_on(&parent.to_string()),
        1_000,
    )
    .unwrap();
    let store = upgraded_from_v8(&ctx, store);

    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert!(
        !only_thread(&store, &canonical).stale,
        "a commit-diff thread from before the upgrade never goes stale either",
    );
}

/// The price of keeping pre-upgrade markers: an oid commented on before the
/// upgrade is judged by its author, so a fetched commit claiming the snapshot
/// author still reads as one. Pinned here so the residual stays a decision and
/// is never rediscovered as a defect. Only a commit commented on before the
/// upgrade pays it.
#[test]
fn a_commit_claiming_the_snapshot_author_commented_on_before_the_mint_record_goes_stale() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let impostor = common::snapshots::a_commit_impersonating_a_snapshot(&ctx);
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_thread_inner(&store, &canonical, a_diff_thread_on(&impostor), 1_000).unwrap();
    let store = upgraded_from_v8(&ctx, store);

    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert!(
        only_thread(&store, &canonical).stale,
        "this residual was accepted in doc-158: a change that removes it reverses that decision",
    );
}

/// A submit with no repository to hand, as a current-file thread's route and
/// a failed repo open both make, must not leave the fetched commit any closer
/// to being read as a snapshot.
#[test]
fn a_commit_claiming_the_snapshot_author_submitted_without_a_repo_never_goes_stale() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let impostor = common::snapshots::a_commit_impersonating_a_snapshot(&ctx);
    submit_thread_into(&store, &canonical, None, a_diff_thread_on(&impostor), 1_000).unwrap();

    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert!(
        !only_thread(&store, &canonical).stale,
        "a commit Trunk never minted is a real commit, by whatever route it was commented on",
    );
}

/// A v8 store's current snapshot pointer may be named by no thread or draft.
/// The pointer is the v8 mint record, so a thread submitted on it after the
/// upgrade still anchors to a snapshot.
#[test]
fn a_snapshot_minted_before_the_mint_record_and_submitted_after_it_goes_stale() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let in_flight =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    let store = upgraded_from_v8(&ctx, store);
    submit_thread_inner(&store, &canonical, a_diff_thread_on(&in_flight), 2_000).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "edited again").unwrap();
    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert!(
        only_thread(&store, &canonical).stale,
        "a snapshot Trunk minted before the upgrade is still a snapshot",
    );
}

/// A staged comment's snapshot is the index pointer, the other half of the v8
/// mint record the upgrade copies.
#[test]
fn a_staged_snapshot_minted_before_the_mint_record_and_submitted_after_it_goes_stale() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    stage(&repo, ctx.repo_path(), "staged");
    let in_flight =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Index, 1_000)
            .unwrap();
    let store = upgraded_from_v8(&ctx, store);
    submit_thread_inner(&store, &canonical, a_diff_thread_on(&in_flight), 2_000).unwrap();

    stage(&repo, ctx.repo_path(), "staged again");
    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert!(
        only_thread(&store, &canonical).stale,
        "a staged snapshot Trunk minted before the upgrade is still a snapshot",
    );
}

fn stage(repo: &git2::Repository, workdir: &std::path::Path, content: &str) {
    std::fs::write(workdir.join("a.txt"), content).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new("a.txt")).unwrap();
    index.write().unwrap();
}

/// The upgrade puts a v8 snapshot pointer in the mint record, so a pin lost
/// after the upgrade is repaired by the next submit, as a pin minted after it
/// would be.
#[test]
fn a_submit_after_the_upgrade_pins_a_snapshot_pointer_from_before_the_mint_record_again() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let pointer =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    let store = upgraded_from_v8(&ctx, store);
    trunk_review::snapshot::prune_snapshot_ref(&repo, git2::Oid::from_str(&pointer).unwrap())
        .unwrap();
    sweep_unanchored_pins(&store, &canonical, ctx.path(), SWEEP_NOW).unwrap();

    submit_thread_into(
        &store,
        &canonical,
        Some(&repo),
        a_diff_thread_on(&pointer),
        SWEEP_NOW,
    )
    .unwrap();

    assert_eq!(
        pinned_snapshot_oids(&repo).unwrap(),
        vec![git2::Oid::from_str(&pointer).unwrap()],
        "a snapshot pointer from before the upgrade is in the mint record, so its pin is repaired",
    );
}

/// The ordinary v8 store: several comments on one unchanged tree share a
/// snapshot, a draft names it too, and another repo's draft names nothing.
/// The upgrade must take all of it, or the store refuses to open.
#[test]
fn a_store_with_many_anchors_on_one_snapshot_upgrades() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let shared =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    submit_thread_inner(&store, &canonical, a_diff_thread_on(&shared), 1_001).unwrap();
    submit_thread_inner(&store, &canonical, a_diff_thread_on(&shared), 1_002).unwrap();
    let drafted = a_diff_thread_on(&shared);
    save_draft_inner(
        &store,
        &canonical,
        "half typed",
        drafted.anchor.as_ref(),
        false,
        1_003,
    )
    .unwrap();
    save_draft_inner(
        &store,
        &canonical.join("elsewhere"),
        "no anchor",
        None,
        false,
        1_004,
    )
    .unwrap();

    let store = upgraded_from_v8(&ctx, store);

    std::fs::write(ctx.repo_path().join("a.txt"), "edited again").unwrap();
    recompute_staleness(&store, &canonical, ctx.path()).unwrap();
    let threads = store
        .read(|conn| {
            let review_id = reviewdb::reviews::active(conn, &canonical)?.unwrap();
            reviewdb::threads::list_for_review(conn, &review_id, Channel::Human)
        })
        .unwrap();
    assert_eq!(threads.len(), 2);
    assert!(
        threads.iter().all(|t| t.stale),
        "both threads on the shared snapshot describe superseded code",
    );
}

/// A collected anchor is stale whatever it was, because the excerpt is the
/// only copy of the code left. Knowing Trunk never minted the oid must not
/// skip the check that the object is gone.
#[test]
fn a_thread_on_a_collected_commit_trunk_never_minted_goes_stale() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let rebased_away = common::snapshots::a_commit_off_every_branch(&ctx);
    submit_thread_inner(&store, &canonical, a_diff_thread_on(&rebased_away), 1_000).unwrap();
    common::snapshots::collect_the_object(&ctx, &rebased_away);

    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert!(
        only_thread(&store, &canonical).stale,
        "the excerpt is all that is left of a collected commit",
    );
}

/// The second residual doc-158 accepts: a snapshot from before the mint record
/// whose pin was reclaimed is not pinned again by a submit after the upgrade,
/// since only the record may say an oid is Trunk's to pin. Pinned here so the
/// decision is never reversed unseen.
#[test]
fn a_submit_after_the_upgrade_does_not_pin_a_snapshot_from_before_the_mint_record() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let legacy = trunk_review::snapshot::snapshot_working_tree(&repo)
        .unwrap()
        .to_string();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let drafted = a_diff_thread_on(&legacy);
    save_draft_inner(
        &store,
        &canonical,
        "half typed",
        drafted.anchor.as_ref(),
        false,
        1_000,
    )
    .unwrap();
    let store = upgraded_from_v8(&ctx, store);

    submit_thread_into(&store, &canonical, Some(&repo), drafted, 2_000).unwrap();

    assert_eq!(
        pinned_snapshot_oids(&repo).unwrap(),
        Vec::<git2::Oid>::new(),
        "this residual was accepted in doc-158: a change that pins it reverses that decision",
    );
}

/// The excerpt is the only surviving copy of the code once the anchor object is
/// collected, so the comment cannot be checked against anything. A reader told
/// the thread is fresh is told the dangerous falsehood.
#[test]
fn a_thread_whose_anchor_object_is_collected_is_stale() {
    let (ctx, store, snapshot) = a_thread_on_a_workdir_snapshot("this line is wrong");
    let canonical = ctx.repo_path().canonicalize().unwrap();

    common::snapshots::collect_the_object(&ctx, &snapshot);
    let changed = recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert_eq!(changed, 1, "the collected thread must change value");
    assert!(
        only_thread(&store, &canonical).stale,
        "a thread whose anchor snapshot is unrecoverable is maximally stale",
    );
}

/// A commit that will not read is not a commit that is gone. A repack can fail
/// a read of a live commit for one pass, and a marker written from that failure
/// tells the reader the code is unrecoverable when it is one retry away.
#[test]
fn a_thread_whose_anchor_object_will_not_read_is_not_marked_stale() {
    let (ctx, store, snapshot) = a_thread_on_a_workdir_snapshot("this line is wrong");
    let canonical = ctx.repo_path().canonicalize().unwrap();
    common::snapshots::make_the_object_unreadable(&ctx, &snapshot);

    let outcome = recompute_staleness(&store, &canonical, ctx.path());

    assert_eq!(
        outcome.map_err(|failure| failure.code),
        Err(Code::GitError),
        "the pass reports the read it could not make",
    );
    assert!(
        !only_thread(&store, &canonical).stale,
        "a failed read says nothing about whether the commit is gone",
    );
}

/// A repo holding `file` at `path`, with a current-file thread pinned to
/// `block` at occurrence `ordinal`. Returns the context and the store.
fn a_repo_with_a_pinned_block(
    path: &str,
    contents: &str,
    block: &str,
    ordinal: u32,
) -> (common::context::TestContext, reviewdb::Store) {
    let ctx = TestContext::builder()
        .with_file(path, contents)
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit_thread_inner(
        &store,
        &canonical,
        SubmitThreadRequest {
            whole_file: false,
            text: "look at this".into(),
            anchor: None,
            commit_oid: None,
            content_pin: Some(trunk_review::types::ContentPin {
                file_path: path.into(),
                block: block.into(),
                ordinal,
                start_line: 1,
                end_line: 1,
            }),
            cached_excerpt: Some(block.into()),
            clears_draft: true,
            delivery: Delivery::Send,
        },
        1_000,
    )
    .unwrap();

    (ctx, store)
}

#[test]
fn refs_refresh_preserves_current_file_staleness_and_resolution() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "pinned\n", "pinned", 1);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "changed\n").unwrap();

    assert_eq!(
        recompute_ref_staleness(&store, &canonical, ctx.path()).unwrap(),
        0
    );
    assert!(!only_thread(&store, &canonical).stale);
    assert_eq!(
        resolve_thread_refs_inner(&store, &canonical, ctx.path(), None).unwrap(),
        [] as [trunk_review::resolution::CommentResolution; 0]
    );
    assert_eq!(
        recompute_staleness(&store, &canonical, ctx.path()).unwrap(),
        1
    );
}

#[test]
fn refs_refresh_preserves_snapshot_supersession() {
    let (ctx, store, _) = a_thread_on_a_workdir_snapshot("snapshot comment");
    let canonical = ctx.repo_path().canonicalize().unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "changed\n").unwrap();

    assert_eq!(
        recompute_ref_staleness(&store, &canonical, ctx.path()).unwrap(),
        0
    );
    assert!(!only_thread(&store, &canonical).stale);
    assert_eq!(
        recompute_staleness(&store, &canonical, ctx.path()).unwrap(),
        1
    );
    assert_eq!(
        recompute_ref_staleness(&store, &canonical, ctx.path()).unwrap(),
        0
    );
    assert!(only_thread(&store, &canonical).stale);
}

#[test]
fn refs_refresh_recovers_a_snapshot_anchor_without_clearing_supersession() {
    let (ctx, store, snapshot) = a_thread_on_a_workdir_snapshot("snapshot comment");
    let canonical = ctx.repo_path().canonicalize().unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "changed\n").unwrap();
    recompute_staleness(&store, &canonical, ctx.path()).unwrap();
    let object = ctx
        .repo_path()
        .join(".git/objects")
        .join(&snapshot[..2])
        .join(&snapshot[2..]);
    let bytes = std::fs::read(&object).unwrap();
    std::fs::remove_file(&object).unwrap();

    let missing = resolve_thread_refs_inner(&store, &canonical, ctx.path(), None).unwrap();

    assert_eq!(missing.len(), 1);
    assert_eq!(
        missing[0].reason,
        Some(trunk_review::resolution::OrphanReason::CommitGone)
    );
    assert!(only_thread(&store, &canonical).stale);

    std::fs::write(&object, bytes).unwrap();
    assert_eq!(
        recompute_ref_staleness(&store, &canonical, ctx.path()).unwrap(),
        0
    );
    let restored = resolve_thread_refs_inner(&store, &canonical, ctx.path(), None).unwrap();

    assert_eq!(restored.len(), 1);
    assert!(restored[0].resolvable);
    assert_eq!(restored[0].reason, None);
    assert!(only_thread(&store, &canonical).stale);
}

#[test]
fn refs_refresh_recovers_a_restored_commit_anchor() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let oid = common::snapshots::a_commit_off_every_branch(&ctx);
    submit_thread_inner(&store, &canonical, a_diff_thread_on(&oid), 1_000).unwrap();
    let object = ctx
        .repo_path()
        .join(".git/objects")
        .join(&oid[..2])
        .join(&oid[2..]);
    let bytes = std::fs::read(&object).unwrap();
    std::fs::remove_file(&object).unwrap();
    assert_eq!(
        recompute_ref_staleness(&store, &canonical, ctx.path()).unwrap(),
        1
    );
    assert!(only_thread(&store, &canonical).stale);
    assert!(
        !resolve_thread_refs_inner(&store, &canonical, ctx.path(), None).unwrap()[0].resolvable
    );
    std::fs::write(&object, bytes).unwrap();

    assert_eq!(
        recompute_ref_staleness(&store, &canonical, ctx.path()).unwrap(),
        1
    );
    assert!(!only_thread(&store, &canonical).stale);
    assert!(resolve_thread_refs_inner(&store, &canonical, ctx.path(), None).unwrap()[0].resolvable);
}

/// The pin's block is taken from the file itself at submit time, not from
/// whatever the frontend sends: the two must agree, and only one of them has
/// the bytes.
#[test]
fn pinning_a_line_range_captures_that_range_from_the_file() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\ntwo\nthree\nfour\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit_current_file_thread_inner(
        &store,
        &canonical,
        ctx.path(),
        "a.txt",
        2,
        3,
        "look at this",
        Delivery::Send,
        false,
        1_000,
    )
    .unwrap();

    let thread = only_thread(&store, &canonical);
    let pin = thread.content_pin.expect("a content pin");
    assert_eq!(pin.block, "two\nthree");
    assert_eq!(
        (pin.start_line, pin.end_line, pin.ordinal),
        (2, 3, 0),
        "the range the user picked, and the first occurrence of that block",
    );
}

/// The submit is handed the line the user selected, so storing it at insert is
/// what lets the comment render inline immediately, instead of waiting for the
/// next repository change to run a stale pass.
#[test]
fn submitting_a_current_file_thread_stores_the_line_the_user_selected() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\ntwo\nthree\nfour\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit_current_file_thread_inner(
        &store,
        &canonical,
        ctx.path(),
        "a.txt",
        2,
        3,
        "look at this",
        Delivery::Send,
        false,
        1_000,
    )
    .unwrap();

    assert_eq!(
        only_thread(&store, &canonical).resolved_start_line,
        Some(2),
        "the user selected line 2 and the insert must persist it",
    );
}

/// The stored line must be the occurrence the user picked, not the first twin.
/// `content_pin::of_lines` echoes the requested start back and searches only to mint the
/// ordinal, so a file with an earlier identical block is what separates "we
/// stored the selection" from "we stored whatever the search found first".
#[test]
fn submitting_against_a_later_twin_stores_that_twins_line() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "dup\nother\ndup\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit_current_file_thread_inner(
        &store,
        &canonical,
        ctx.path(),
        "a.txt",
        3,
        3,
        "look at this",
        Delivery::Send,
        false,
        1_000,
    )
    .unwrap();

    let thread = only_thread(&store, &canonical);

    assert_eq!(
        (
            thread.resolved_start_line,
            thread.content_pin.map(|p| p.ordinal)
        ),
        (Some(3), Some(1)),
        "the second occurrence, at line 3, not the first at line 1",
    );
}

/// The insert and the stale pass write the same column, so the pass must leave a
/// freshly submitted line alone and still be free to clear it when the block goes.
#[test]
fn a_recompute_over_an_unchanged_file_leaves_the_submitted_line_alone() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "alpha\nbravo\ncharlie\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_current_file_thread_inner(
        &store,
        &canonical,
        ctx.path(),
        "a.txt",
        2,
        2,
        "look at this",
        Delivery::Send,
        false,
        1_000,
    )
    .unwrap();

    let changed = recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert_eq!(changed, 0, "nothing moved, so nothing is written");
    assert_eq!(only_thread(&store, &canonical).resolved_start_line, Some(2));
}

/// Losing the block clears the line as well as setting the marker: they are one
/// condition, and the frontend renders inline on the line alone.
#[test]
fn losing_the_pinned_block_clears_the_resolved_line() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "alpha\nbravo\ncharlie\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_current_file_thread_inner(
        &store,
        &canonical,
        ctx.path(),
        "a.txt",
        2,
        2,
        "look at this",
        Delivery::Send,
        false,
        1_000,
    )
    .unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "alpha\ncharlie\n").unwrap();
    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    let gone = only_thread(&store, &canonical);
    assert_eq!((gone.resolved_start_line, gone.stale), (None, true));
}

/// Restoring the block restores the line, not just the marker: the frontend
/// renders inline on the line alone, so a thread whose marker cleared while its
/// line stayed NULL would read fresh in the panel and appear nowhere in the file.
#[test]
fn restoring_the_pinned_block_restores_the_resolved_line() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "alpha\nbravo\ncharlie\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_current_file_thread_inner(
        &store,
        &canonical,
        ctx.path(),
        "a.txt",
        2,
        2,
        "look at this",
        Delivery::Send,
        false,
        1_000,
    )
    .unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "alpha\ncharlie\n").unwrap();
    recompute_staleness(&store, &canonical, ctx.path()).unwrap();
    assert_eq!(only_thread(&store, &canonical).resolved_start_line, None);

    std::fs::write(ctx.repo_path().join("a.txt"), "alpha\nbravo\ncharlie\n").unwrap();
    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    let back = only_thread(&store, &canonical);
    assert_eq!(
        (back.resolved_start_line, back.stale),
        (Some(2), false),
        "restoring the block restores the line the frontend renders at",
    );
}

#[test]
fn pinning_a_nested_file_keeps_its_full_path() {
    let ctx = TestContext::builder()
        .with_file("nested/a.txt", "one\ntwo\nthree\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit_current_file_thread_inner(
        &store,
        &canonical,
        ctx.path(),
        "nested/a.txt",
        2,
        2,
        "look at this",
        Delivery::Send,
        false,
        1_000,
    )
    .unwrap();

    let thread = only_thread(&store, &canonical);
    let pin = thread.content_pin.expect("a content pin");
    assert_eq!(pin.file_path, "nested/a.txt");
    assert_eq!(pin.block, "two");
}

/// The ordinal must name the occurrence the user actually selected, not the
/// first one in the file, or the thread renders against the wrong twin.
#[test]
fn pinning_a_later_twin_records_its_own_ordinal() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "dup\nother\ndup\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    submit_current_file_thread_inner(
        &store,
        &canonical,
        ctx.path(),
        "a.txt",
        3,
        3,
        "this one",
        Delivery::Send,
        false,
        1_000,
    )
    .unwrap();

    let pin = only_thread(&store, &canonical)
        .content_pin
        .expect("a content pin");
    assert_eq!(
        pin.ordinal, 1,
        "the third line is the second occurrence of 'dup'",
    );
}

#[test]
fn a_current_file_thread_whose_block_left_the_file_is_stale() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "one\ntwo\nthree\n", "two", 0);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "one\nthree\n").unwrap();
    let changed = recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert_eq!(changed, 1, "the thread's value must change");
    assert!(
        only_thread(&store, &canonical).stale,
        "a pinned block that occurs nowhere in the file is stale",
    );
}

/// A store holding one whole-file comment on `a.txt` as it reads now. `lines`
/// is the range the view sent, which can lag the file it was opened on.
fn a_whole_file_comment_on(
    contents: &str,
    lines: u32,
) -> (TestContext, reviewdb::Store, std::path::PathBuf) {
    let ctx = TestContext::builder()
        .with_file("a.txt", contents)
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    submit_current_file_thread_inner(
        &store,
        &canonical,
        ctx.path(),
        "a.txt",
        1,
        lines,
        "about the whole file",
        Delivery::Send,
        true,
        1_000,
    )
    .unwrap();

    (ctx, store, canonical)
}

/// The whole-file comment on `before` once `a.txt` reads `after`.
fn whole_file_comment_after_edit(before: &str, after: &str) -> reviewdb::threads::Thread {
    let lines = u32::try_from(before.lines().count()).unwrap();
    let (ctx, store, canonical) = a_whole_file_comment_on(before, lines);

    std::fs::write(ctx.repo_path().join("a.txt"), after).unwrap();
    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    only_thread(&store, &canonical)
}

/// Appending leaves the old content intact as a block, which is the edit a
/// block search alone would miss.
#[test]
fn a_whole_file_current_file_thread_goes_stale_when_a_line_is_appended() {
    let thread = whole_file_comment_after_edit("one\ntwo\nthree\n", "one\ntwo\nthree\nfour\n");

    assert!(thread.stale);
}

#[test]
fn a_whole_file_current_file_thread_goes_stale_when_its_final_newline_is_removed() {
    let thread = whole_file_comment_after_edit("one\ntwo\nthree\n", "one\ntwo\nthree");

    assert!(thread.stale);
}

#[test]
fn a_whole_file_current_file_thread_goes_stale_when_its_line_endings_change() {
    let thread = whole_file_comment_after_edit("one\ntwo\nthree\n", "one\r\ntwo\r\nthree\r\n");

    assert!(thread.stale);
}

#[test]
fn a_stale_whole_file_current_file_thread_still_hangs_above_the_file() {
    let thread = whole_file_comment_after_edit("one\ntwo\nthree\n", "one\ntwo\nthree\nfour\n");

    assert_eq!(thread.resolved_start_line, Some(1));
}

#[test]
fn a_whole_file_current_file_thread_on_an_unchanged_file_is_not_stale() {
    let thread = whole_file_comment_after_edit("one\ntwo\nthree\n", "one\ntwo\nthree\n");

    assert!(!thread.stale);
}

#[test]
fn a_whole_file_current_file_thread_on_a_file_ending_in_a_blank_line_is_not_stale() {
    let thread = whole_file_comment_after_edit("one\ntwo\n\n", "one\ntwo\n\n");

    assert!(!thread.stale);
}

/// The view's range is as old as the composer, so a file that grew while the
/// comment was written would otherwise be pinned short and read stale at once.
#[test]
fn a_whole_file_current_file_thread_covers_the_file_as_it_reads_at_submit() {
    let (ctx, store, canonical) = a_whole_file_comment_on("one\ntwo\nthree\n", 2);

    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    let thread = only_thread(&store, &canonical);
    assert!(!thread.stale);
    assert_eq!(thread.content_pin.map(|pin| pin.end_line), Some(3));
}

#[test]
fn a_current_file_thread_whose_block_is_still_there_is_not_stale() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "one\ntwo\nthree\n", "two", 0);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "zero\none\ntwo\nthree\n").unwrap();
    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    let thread = only_thread(&store, &canonical);
    assert!(
        !thread.stale,
        "inserting lines above the anchor is an edit elsewhere, not staleness",
    );
    assert_eq!(
        thread.resolved_start_line,
        Some(3),
        "the backend resolves the line the block moved to, so the frontend never searches",
    );
}

#[test]
fn a_current_file_thread_on_a_worktree_symlink_is_stale() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "PINNED_BLOCK\n", "PINNED_BLOCK", 0);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    std::fs::write(ctx.repo_path().join("secret.env"), "PINNED_BLOCK\n").unwrap();
    std::fs::remove_file(ctx.repo_path().join("a.txt")).unwrap();
    std::os::unix::fs::symlink("secret.env", ctx.repo_path().join("a.txt")).unwrap();

    let changed = recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert_eq!(changed, 1);
    assert!(only_thread(&store, &canonical).stale);
}

#[test]
fn a_current_file_thread_below_a_symlinked_parent_is_stale() {
    let (ctx, store) =
        a_repo_with_a_pinned_block("alias/private", "PINNED_BLOCK\n", "PINNED_BLOCK", 0);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    std::fs::remove_file(ctx.repo_path().join("alias/private")).unwrap();
    std::fs::remove_dir(ctx.repo_path().join("alias")).unwrap();
    std::fs::write(ctx.repo_path().join(".git/private"), "PINNED_BLOCK\n").unwrap();
    std::os::unix::fs::symlink(".git", ctx.repo_path().join("alias")).unwrap();

    let changed = recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert_eq!(changed, 1);
    assert!(only_thread(&store, &canonical).stale);
}

#[test]
fn removing_only_the_index_entry_keeps_a_matching_current_file_thread_fresh() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "PINNED_BLOCK\n", "PINNED_BLOCK", 0);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let repo = git2::Repository::open(ctx.repo_path()).unwrap();
    let mut index = repo.index().unwrap();
    index.remove_path(std::path::Path::new("a.txt")).unwrap();
    index.write().unwrap();

    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert!(!only_thread(&store, &canonical).stale);
}

/// The ratified bend of criterion 9. The anchored occurrence is deleted, a
/// byte-identical twin survives, and no marker is raised.
#[test]
fn deleting_the_anchored_occurrence_with_a_twin_alive_raises_no_marker() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "dup\nother\ndup\n", "dup", 1);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "dup\nother\n").unwrap();
    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert!(
        !only_thread(&store, &canonical).stale,
        "a byte-identical surviving twin raises no marker — user-ratified 2026-08-12",
    );
}

#[test]
fn deleting_an_earlier_twin_raises_no_marker() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "dup\nother\ndup\n", "dup", 1);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "other\ndup\n").unwrap();
    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert!(
        !only_thread(&store, &canonical).stale,
        "deleting a twin above the anchor is an edit elsewhere, not staleness",
    );
}

#[test]
fn a_current_file_thread_whose_file_was_deleted_is_stale() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "one\ntwo\nthree\n", "two", 0);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    std::fs::remove_file(ctx.repo_path().join("a.txt")).unwrap();
    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    let thread = only_thread(&store, &canonical);
    assert!(
        thread.stale,
        "no file means no content, and no content is stale"
    );
    assert_eq!(
        thread.cached_excerpt.as_deref(),
        Some("two"),
        "a stale thread still renders from its excerpt in the panel",
    );
}

/// The pin copies the file's bytes into the store, as `pin_block` and as the
/// excerpt the panel and the published document both render. A path the index
/// does not hold as a regular file must never reach that read: a gitignored
/// `.env` and `.git/config` both sit inside the repository root, so the escape
/// guard alone does not refuse them.
#[test]
fn pinning_refuses_a_path_the_index_does_not_hold() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("secret.env"), "TOKEN=abc123").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    for path in ["secret.env", ".git/config"] {
        let err = submit_current_file_thread_inner(
            &store,
            &canonical,
            ctx.path(),
            path,
            1,
            1,
            "look",
            Delivery::Send,
            false,
            1_000,
        )
        .unwrap_err();

        assert_eq!(
            err.code,
            Code::NotFound,
            "{path} is not a tracked file and its bytes must not reach the store",
        );
    }
}

/// A symlink the index tracks points wherever it likes, and the read follows it.
/// The index mode is what tells a regular file from one.
#[test]
fn pinning_refuses_a_tracked_symlink() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("secret.env"), "TOKEN=abc123").unwrap();
    std::os::unix::fs::symlink("secret.env", ctx.repo_path().join("link")).unwrap();
    let repo = git2::Repository::open(ctx.repo_path()).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new("link")).unwrap();
    index.write().unwrap();

    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let err = submit_current_file_thread_inner(
        &store,
        &canonical,
        ctx.path(),
        "link",
        1,
        1,
        "look",
        Delivery::Send,
        false,
        1_000,
    )
    .unwrap_err();

    assert_eq!(
        err.code,
        Code::NotFound,
        "a tracked symlink reads whatever it points at, so trackedness alone is not enough",
    );
}

#[test]
fn pinning_refuses_a_regular_index_entry_replaced_by_a_symlink_before_writing() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "tracked")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("secret.env"), "DUMMY_SECRET").unwrap();
    std::fs::remove_file(ctx.repo_path().join("a.txt")).unwrap();
    std::os::unix::fs::symlink("secret.env", ctx.repo_path().join("a.txt")).unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let error = submit_current_file_thread_inner(
        &store,
        &canonical,
        ctx.path(),
        "a.txt",
        1,
        1,
        "look",
        Delivery::Send,
        false,
        1_000,
    )
    .unwrap_err();

    assert_eq!(error.code, Code::NotFound);
    assert!(!error.message.contains("DUMMY_SECRET"));
    assert_eq!(thread_count(&store, &canonical), 0);
}

#[test]
fn pinning_refuses_a_regular_index_entry_below_a_symlinked_parent_before_writing() {
    let ctx = TestContext::builder()
        .with_file("alias/private", "tracked")
        .with_commit("c1")
        .build();
    std::fs::remove_file(ctx.repo_path().join("alias/private")).unwrap();
    std::fs::remove_dir(ctx.repo_path().join("alias")).unwrap();
    std::fs::write(ctx.repo_path().join(".git/private"), "DUMMY_SECRET").unwrap();
    std::os::unix::fs::symlink(".git", ctx.repo_path().join("alias")).unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let error = submit_current_file_thread_inner(
        &store,
        &canonical,
        ctx.path(),
        "alias/private",
        1,
        1,
        "look",
        Delivery::Send,
        false,
        1_000,
    )
    .unwrap_err();

    assert_eq!(error.code, Code::NotFound);
    assert!(!error.message.contains("DUMMY_SECRET"));
    assert_eq!(thread_count(&store, &canonical), 0);
}

#[test]
fn pinning_reports_an_unreadable_index_as_not_found_before_writing() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "tracked")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join(".git/index"), "not a git index").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let error = submit_current_file_thread_inner(
        &store,
        &canonical,
        ctx.path(),
        "a.txt",
        1,
        1,
        "look",
        Delivery::Send,
        false,
        1_000,
    )
    .unwrap_err();

    assert_eq!(error.code, Code::NotFound);
    assert_eq!(thread_count(&store, &canonical), 0);
}

/// The current-file view refuses a file by git's own rule, a NUL in its first
/// 8000 bytes, so a pin on such a file is a pin on lines nobody could have
/// selected. Line 2 here is plain text, which is what tells this rule from one
/// that only reads the pinned range. The review document renders stored rows
/// only, so a refused pin is also the observed control bytes kept out of it.
#[test]
fn pinning_refuses_a_file_the_current_file_view_calls_binary() {
    let ctx = TestContext::builder()
        .with_binary_file("b.bin", &[0, 1, 2, 3, b'\n', b'A', b'B', b'\n'])
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let error = submit_current_file_thread_inner(
        &store,
        &canonical,
        ctx.path(),
        "b.bin",
        2,
        2,
        "look",
        Delivery::Send,
        false,
        1_000,
    )
    .unwrap_err();

    assert_eq!(error.code, Code::NotFound);
    assert_eq!(thread_count(&store, &canonical), 0);
}

/// The pin is a store row, so a fresh process reads it back on the same lines.
/// Closing and reopening the store is what a restart is, from the thread's side.
/// NUL is valid UTF-8, so a strict decode alone keeps this thread fresh at a
/// line the current-file view has no row for. The view's rule is the one that
/// decides whether a file has lines at all, so the recompute reads by it too.
#[test]
fn a_current_file_thread_whose_file_turned_binary_is_stale() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "one\ntwo\nthree\n", "two", 0);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), b"\0\ntwo\n").unwrap();
    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert!(
        only_thread(&store, &canonical).stale,
        "the block still occurs, but the view shows this file as binary with no line to carry a comment",
    );
}

#[test]
fn a_current_file_thread_survives_a_restart_on_the_same_lines() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one\ntwo\nthree\n")
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    {
        let store = reviewdb::open(ctx.data_dir()).unwrap();
        submit_current_file_thread_inner(
            &store,
            &canonical,
            ctx.path(),
            "a.txt",
            2,
            2,
            "look",
            Delivery::Send,
            false,
            1_000,
        )
        .unwrap();
    }

    let store = reviewdb::open(ctx.data_dir()).unwrap();

    let pin = only_thread(&store, &canonical)
        .content_pin
        .expect("the pin survives the reopen");
    assert_eq!(
        (pin.block.as_str(), pin.start_line, pin.end_line),
        ("two", 2, 2),
        "a restart must find the thread on the lines it was written against",
    );
}

/// A rename leaves nothing at the pinned path, so it collapses to the same rule
/// as a deletion: no content, no match, stale. No rename detection is needed.
#[test]
fn a_current_file_thread_whose_file_was_renamed_is_stale() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "one\ntwo\nthree\n", "two", 0);
    let canonical = ctx.repo_path().canonicalize().unwrap();

    std::fs::rename(ctx.repo_path().join("a.txt"), ctx.repo_path().join("b.txt")).unwrap();
    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert!(
        only_thread(&store, &canonical).stale,
        "a rename leaves the pinned path empty, which is the same as a deletion",
    );
}

/// The marker clears the moment the content comes back — the spec's own
/// branch-switch example, which is what separates content staleness from
/// snapshot supersession.
#[test]
fn the_marker_clears_when_the_block_returns() {
    let (ctx, store) = a_repo_with_a_pinned_block("a.txt", "one\ntwo\nthree\n", "two", 0);
    let canonical = ctx.repo_path().canonicalize().unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "one\nthree\n").unwrap();
    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    std::fs::write(ctx.repo_path().join("a.txt"), "one\ntwo\nthree\n").unwrap();
    let changed = recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert_eq!(changed, 1);
    assert!(
        !only_thread(&store, &canonical).stale,
        "undoing the edit brings the block back and the marker clears",
    );
}

fn only_thread(store: &reviewdb::Store, canonical: &std::path::Path) -> reviewdb::threads::Thread {
    store
        .read(|conn| {
            let review_id = reviewdb::reviews::active(conn, canonical)?.unwrap();
            let mut listed = reviewdb::threads::list_for_review(conn, &review_id, Channel::Human)?;
            Ok(listed.remove(0))
        })
        .unwrap()
}

fn thread_count(store: &reviewdb::Store, canonical: &std::path::Path) -> usize {
    store
        .read(|connection| {
            let Some(review_id) = reviewdb::reviews::active(connection, canonical)? else {
                return Ok(0);
            };
            Ok(reviewdb::threads::list_for_review(connection, &review_id, Channel::Human)?.len())
        })
        .unwrap()
}

#[test]
fn a_staleness_pass_that_changes_nothing_leaves_the_revision_alone() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let snapshot =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let mut request = submission("still true");
    request.anchor = Some(Anchor {
        commit_oid: snapshot,
        file_path: "a.txt".to_string(),
        source: Source::Diff,
        side: Side::New,
        start_line: 1,
        end_line: 1,
    });
    submit_thread_into(&store, &canonical, Some(&repo), request, 1_000).unwrap();
    let before = store.read(reviewdb::revision).unwrap();

    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert_eq!(
        before,
        store.read(reviewdb::revision).unwrap(),
        "the watcher fires on .git writes too, so a pass that moved no thread must not \
         make every window refetch every thread",
    );
}

#[test]
fn a_staleness_pass_that_moves_a_thread_announces_it() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let snapshot =
        ensure_review_snapshot_inner(&store, &canonical, ctx.path(), SnapshotKind::Workdir, 1_000)
            .unwrap();
    let repo = git2::Repository::open(ctx.path()).unwrap();
    let mut request = submission("this line is wrong");
    request.anchor = Some(Anchor {
        commit_oid: snapshot,
        file_path: "a.txt".to_string(),
        source: Source::Diff,
        side: Side::New,
        start_line: 1,
        end_line: 1,
    });
    submit_thread_into(&store, &canonical, Some(&repo), request, 1_000).unwrap();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited again").unwrap();
    let before = store.read(reviewdb::revision).unwrap();

    recompute_staleness(&store, &canonical, ctx.path()).unwrap();

    assert!(
        store.read(reviewdb::revision).unwrap() > before,
        "a thread that went stale must reach the panel and the CLI watcher",
    );
}

/// The cost of one recompute pass over a repo carrying 50 threads, because the
/// pass runs on every repo-changed event and the watcher fires on `.git` writes
/// too. The duration is printed rather than asserted: any threshold loose enough
/// not to flake on a loaded machine is too loose to catch a regression, so it
/// would read as a guard without being one. What is asserted is that the pass
/// really ran over the threads, so the number describes the work it claims to.
#[test]
fn a_fifty_thread_recompute_pass_is_reported() {
    use std::fmt::Write as _;
    let mut content = String::new();
    for i in 0..500 {
        writeln!(content, "line {i}").unwrap();
    }
    let ctx = TestContext::builder()
        .with_file("a.txt", &content)
        .with_commit("c1")
        .build();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    for i in 0..50u32 {
        submit_current_file_thread_inner(
            &store,
            &canonical,
            ctx.path(),
            "a.txt",
            i + 1,
            i + 1,
            "look",
            Delivery::Send,
            false,
            1_000,
        )
        .unwrap();
    }

    let started = std::time::Instant::now();
    recompute_staleness(&store, &canonical, ctx.path()).unwrap();
    let elapsed = started.elapsed();

    println!("recompute over 50 current-file threads: {elapsed:?}");
    assert!(
        !only_thread(&store, &canonical).stale,
        "the pass must have actually run over threads whose blocks are all present",
    );
}

#[test]
fn a_review_lists_the_commits_its_threads_sit_on_in_the_order_they_arrived() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let note = |oid: &str| SubmitThreadRequest {
        whole_file: false,
        text: "a note about the commit".to_string(),
        anchor: None,
        commit_oid: Some(oid.to_string()),
        content_pin: None,
        cached_excerpt: None,
        clears_draft: false,
        delivery: Delivery::Send,
    };
    submit_thread_inner(&store, &canonical, note("deadbeef"), 1_000).unwrap();
    submit_thread_inner(&store, &canonical, submission("on a line"), 1_001).unwrap();
    submit_thread_inner(&store, &canonical, note("deadbeef"), 1_002).unwrap();
    let id = only_review(&store, &canonical).id;

    let oids = store.read(|c| reviewdb::commits::threaded(c, &id)).unwrap();

    assert_eq!(
        oids,
        vec!["deadbeef".to_string(), "abc123def456".to_string()]
    );
}
