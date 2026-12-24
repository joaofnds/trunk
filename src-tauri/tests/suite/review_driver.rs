//! The review commands of the whole application, sent as the window sends them.

mod answers;

use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tauri::{Event, Listener, Manager};
use trunk_git::environment::Environment;
use trunk_git::error::TrunkError;
use trunk_git::graph_input::GraphSnapshot;
use trunk_lib::activity::ActivityState;
use trunk_lib::commands::review::{follow_on_publication, follow_rewritten_commits};
use trunk_lib::headless::Headless;
use trunk_lib::state::CommitCache;
use trunk_review::anchor::Anchor;
use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::reviewdb::ids::{ReplyId, ReviewId, ThreadId};

pub(crate) use answers::{ReviewContents, Reviews, Thread};

use crate::common::application::{ApplicationHarness, invoke};
use crate::common::context::TestContext;

pub(crate) struct ReviewDriver<'a> {
    ctx: &'a TestContext,
    application: Headless,
    announced: Arc<Mutex<bool>>,
}

impl TestContext {
    /// The application with this repository open in it.
    pub(crate) fn review(&self) -> ReviewDriver<'_> {
        let driver = self.review_before_opening();
        driver.open();

        driver
    }

    /// The application before it opens this repository.
    pub(crate) fn review_before_opening(&self) -> ReviewDriver<'_> {
        let application = ApplicationHarness::setup(env!("CARGO_BIN_EXE_trunk"))
            .with_environment(Environment::from_iter([(
                "TRUNK_DATA_DIR",
                self.data_dir(),
            )]))
            .boot();
        // The mock runtime never runs the setup that starts this.
        follow_on_publication(application.app().handle());

        let announced = Arc::new(Mutex::new(false));
        let heard = Arc::clone(&announced);
        application.app().listen("reviews-changed", move |event| {
            if names_a_repository(&event) {
                *heard.lock().unwrap() = true;
            }
        });

        ReviewDriver {
            ctx: self,
            application,
            announced,
        }
    }
}

/// The poll of the store announces a write by any process, and names no repository.
fn names_a_repository(announcement: &Event) -> bool {
    announcement.payload() != "null"
}

impl ReviewDriver<'_> {
    pub(crate) fn open(&self) {
        self.send::<()>("open_repo", json!({ "path": self.ctx.path() }))
            .unwrap();
    }

    /// Bring the graph up to date, as the window does once a change is reported.
    pub(crate) fn refresh_graph(&self) {
        self.send::<Value>(
            "refresh_commit_graph",
            json!({ "path": self.ctx.path(), "loaded": 0, "shownRevision": null }),
        )
        .unwrap();
    }

    pub(crate) fn hide_ref(&self, full_ref: &str) {
        self.send::<Value>(
            "set_ref_visibility",
            json!({
                "path": self.ctx.path(),
                "visibility": { "hiddenRefs": [full_ref] },
                "loaded": 0,
            }),
        )
        .unwrap();
    }

    pub(crate) fn add_thread(
        &self,
        text: &str,
        anchor: &Anchor,
        cached_excerpt: &str,
    ) -> Result<(), TrunkError> {
        self.send(
            "add_thread",
            json!({
                "path": self.ctx.path(),
                "text": text,
                "anchor": anchor,
                "cachedExcerpt": cached_excerpt,
                "delivery": Delivery::Send,
                "wholeFile": false,
            }),
        )
    }

    pub(crate) fn add_reply(&self, thread_id: &ThreadId, text: &str) -> Result<(), TrunkError> {
        self.send(
            "add_reply",
            json!({
                "path": self.ctx.path(),
                "threadId": thread_id,
                "text": text,
                "delivery": Delivery::Send,
            }),
        )
    }

    pub(crate) fn mark_replies_seen(&self, ids: &[ReplyId]) -> Result<usize, TrunkError> {
        self.send(
            "mark_replies_seen",
            json!({ "path": self.ctx.path(), "ids": ids }),
        )
    }

    pub(crate) fn delete_review(&self, review_id: &ReviewId) -> Result<(), TrunkError> {
        self.send(
            "delete_review",
            json!({ "path": self.ctx.path(), "reviewId": review_id }),
        )
    }

    pub(crate) fn read_reviews(&self) -> Result<Reviews, TrunkError> {
        self.send("read_reviews", json!({ "path": self.ctx.path() }))
    }

    pub(crate) fn read_review(&self, review_id: &ReviewId) -> Result<ReviewContents, TrunkError> {
        self.send(
            "read_review",
            json!({ "path": self.ctx.path(), "reviewId": review_id }),
        )
    }

    /// The threads of the active review.
    pub(crate) fn threads(&self) -> Vec<Thread> {
        self.read_reviews()
            .unwrap()
            .active
            .map_or_else(Vec::new, |active| active.threads)
    }

    /// The full staleness pass a working-tree change starts.
    pub(crate) fn refresh_staleness(&self) -> Result<usize, TrunkError> {
        self.send(
            "refresh_thread_staleness",
            json!({ "path": self.ctx.path() }),
        )
    }

    /// The narrower pass a refs-only change starts while the tab is on screen.
    pub(crate) fn refresh_ref_staleness(&self) -> Result<usize, TrunkError> {
        self.send(
            "refresh_thread_ref_staleness",
            json!({ "path": self.ctx.path() }),
        )
    }

    /// An agent's reply, written straight to the store as the CLI writes it from another
    /// process.
    pub(crate) fn agent_reply(&self, thread_id: &ThreadId, text: &str) -> ReplyId {
        let canonical = self.ctx.repo_path().canonicalize().unwrap();
        let store = reviewdb::open(self.ctx.data_dir()).unwrap();

        store
            .write(|tx| {
                reviewdb::replies::add(
                    tx,
                    &canonical,
                    thread_id,
                    text,
                    Channel::Agent,
                    Delivery::Send,
                    1_001,
                )
            })
            .unwrap()
    }

    /// The graph the application holds for this repository now.
    pub(crate) fn published_graph(&self) -> GraphSnapshot {
        self.application
            .app()
            .state::<CommitCache>()
            .snapshot(self.ctx.path())
            .unwrap()
    }

    /// A follow decided against `published`, the way a task started by an earlier
    /// publication or recheck runs once a newer graph has been published.
    pub(crate) fn follow_against(
        &self,
        store: &reviewdb::Store,
        published: &GraphSnapshot,
    ) -> usize {
        let canonical = self.ctx.repo_path().canonicalize().unwrap();

        follow_rewritten_commits(
            store,
            &canonical,
            self.ctx.path(),
            Some(published),
            &self.application.app().state::<CommitCache>(),
        )
        .unwrap()
    }

    /// Block until the work the application started on its own, such as the follow a
    /// publication starts, has finished, its announcement included.
    ///
    /// Receiving that announcement is not enough: a listener runs inside the emit, and an
    /// emit made while another is still calling its listeners is queued until that one
    /// ends, so a test that acts on the first wake can miss the announcement of what it
    /// does next. The update drain waits for every admitted worker, so this drains and
    /// reopens.
    pub(crate) fn wait_for_background_work(&self) {
        let activity = self.application.app().state::<ActivityState>();
        let permit = activity.begin_drain().unwrap();
        activity.wait_for_preparation(&permit).unwrap();
        activity.cancel_prepare(&permit).unwrap();
    }

    /// Each announcement from now on that this repository's reviews changed.
    pub(crate) fn announcements(&self) -> Receiver<()> {
        let (tell, told) = mpsc::channel();
        self.application
            .app()
            .listen("reviews-changed", move |event| {
                if names_a_repository(&event) {
                    let _ = tell.send(());
                }
            });

        told
    }

    pub(crate) fn has_announced(&self) -> bool {
        *self.announced.lock().unwrap()
    }

    /// Forget what was announced so far, so a test reads only what comes next.
    pub(crate) fn forget_announcements(&self) {
        *self.announced.lock().unwrap() = false;
    }

    fn send<T: DeserializeOwned>(&self, command: &str, args: Value) -> Result<T, TrunkError> {
        invoke(self.application.caller(), command, args)
            .map(|answer| serde_json::from_value(answer).unwrap())
            .map_err(|refused| serde_json::from_value(refused).unwrap())
    }
}
