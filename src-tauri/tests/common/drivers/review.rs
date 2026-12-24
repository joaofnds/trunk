use crate::common::context::TestContext;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use tauri::test::MockRuntime;
use tauri::{Listener, Manager};
use trunk_git::environment::Environment;
use trunk_git::error::TrunkError;
use trunk_lib::commands::review::{
    RenderedThread, RepositoryReviews, ReviewContents, add_reply, add_thread, delete_review,
    follow_on_publication, follow_rewritten_commits, mark_replies_seen, read_review, read_reviews,
    refresh_thread_ref_staleness, refresh_thread_staleness,
};
use trunk_lib::state::{
    CommitCache, GraphCache, GraphRebuild, RefVisibilityState, RepoState, ReviewStoreState,
    StoreSlot, SweptRepos,
};
use trunk_review::anchor::Anchor;
use trunk_review::channel::Channel;
use trunk_review::delivery::Delivery;
use trunk_review::reviewdb;
use trunk_review::reviewdb::ids::{ReplyId, ReviewId, ThreadId};

/// Drives review commands against a real `mock_app`, the only seam that reaches
/// `add_thread`'s and `add_reply`'s emit: it lives in `RepoReviews::change`,
/// which only the commands go through, so this owns the state they need.
pub struct ReviewDriver<'a> {
    ctx: &'a TestContext,
    app: tauri::App<MockRuntime>,
    fired: Arc<Mutex<bool>>,
}

impl TestContext {
    /// A `TRUNK_DATA_DIR` in the environment is the whole answer to where the store is,
    /// so the driver never needs the Tauri resolver `MockRuntime` cannot serve.
    pub fn review(&self) -> ReviewDriver<'_> {
        let app = tauri::test::mock_app();
        app.manage(Environment::from_iter([(
            "TRUNK_DATA_DIR",
            self.data_dir(),
        )]));
        app.manage(trunk_lib::activity::ActivityState::default());
        app.manage(RepoState(Mutex::new(self.state_map().clone())));
        app.manage(ReviewStoreState(StoreSlot::default()));
        app.manage(SweptRepos::default());
        app.manage(CommitCache::new(GraphCache::default()));
        app.manage(RefVisibilityState::default());
        follow_on_publication(app.handle());

        let fired = Arc::new(Mutex::new(false));
        let fired_handle = Arc::clone(&fired);
        app.listen("reviews-changed", move |_| {
            *fired_handle.lock().unwrap() = true;
        });

        ReviewDriver {
            ctx: self,
            app,
            fired,
        }
    }
}

impl ReviewDriver<'_> {
    pub fn add_thread(
        &self,
        text: &str,
        anchor: Anchor,
        cached_excerpt: &str,
    ) -> Result<(), TrunkError> {
        tauri::async_runtime::block_on(add_thread(
            self.app
                .state::<trunk_lib::activity::ActivityState>()
                .acquire()
                .unwrap(),
            self.ctx.path().to_string(),
            text.to_string(),
            anchor,
            cached_excerpt.to_string(),
            Delivery::Send,
            false,
            self.app.handle().clone(),
        ))
    }

    pub fn add_reply(&self, thread_id: &ThreadId, text: &str) -> Result<(), TrunkError> {
        tauri::async_runtime::block_on(add_reply(
            self.app
                .state::<trunk_lib::activity::ActivityState>()
                .acquire()
                .unwrap(),
            self.ctx.path().to_string(),
            thread_id.clone(),
            text.to_string(),
            Delivery::Send,
            self.app.handle().clone(),
        ))
    }

    pub fn delete_review(&self, review_id: &ReviewId) -> Result<(), TrunkError> {
        tauri::async_runtime::block_on(delete_review(
            self.app
                .state::<trunk_lib::activity::ActivityState>()
                .acquire()
                .unwrap(),
            self.ctx.path().to_string(),
            review_id.clone(),
            self.app.handle().clone(),
        ))
    }

    /// Writes an agent reply straight to the store, the way the CLI does from
    /// another process, so the app has emitted nothing for it.
    pub fn agent_reply(&self, thread_id: &ThreadId, text: &str) -> ReplyId {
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

    pub fn mark_replies_seen(&self, ids: &[ReplyId]) -> Result<usize, TrunkError> {
        tauri::async_runtime::block_on(mark_replies_seen(
            self.app
                .state::<trunk_lib::activity::ActivityState>()
                .acquire()
                .unwrap(),
            self.ctx.path().to_string(),
            ids.to_vec(),
            self.app.handle().clone(),
        ))
    }

    /// The threads of the active review, read as the window reads them.
    pub fn threads(&self) -> Vec<RenderedThread> {
        self.publish_graph();
        let reviews = self.read_reviews().expect("the reviews did not read");

        reviews
            .active
            .map_or_else(Vec::new, |active| active.threads)
    }

    pub fn read_reviews(&self) -> Result<RepositoryReviews, TrunkError> {
        tauri::async_runtime::block_on(read_reviews(
            self.app
                .state::<trunk_lib::activity::ActivityState>()
                .acquire()
                .unwrap(),
            self.ctx.path().to_string(),
            self.app.state::<SweptRepos>(),
            self.app.state::<CommitCache>(),
            self.app.handle().clone(),
        ))
    }

    pub fn read_review(&self, review_id: ReviewId) -> Result<ReviewContents, TrunkError> {
        tauri::async_runtime::block_on(read_review(
            self.app
                .state::<trunk_lib::activity::ActivityState>()
                .acquire()
                .unwrap(),
            self.ctx.path().to_string(),
            review_id,
            self.app.state::<CommitCache>(),
            self.app.handle().clone(),
        ))
    }

    /// Capture the repository's graph and publish it through the commit cache,
    /// as opening the repository or the file watcher does.
    pub fn publish_graph(&self) {
        let cache = self.app.state::<CommitCache>();
        let visibility = self.app.state::<RefVisibilityState>();
        let location = self.ctx.repo_path().to_path_buf();

        tauri::async_runtime::block_on(
            GraphRebuild::new(
                trunk_lib::activity::ActivityState::default()
                    .acquire()
                    .unwrap(),
                &cache,
                &visibility,
            )
            .rebuild(self.ctx.path().to_string(), move || {
                trunk_lib::state::OpenRepo::new(location).read_graph()
            }),
        )
        .unwrap();
    }

    /// The full staleness pass a working-tree change starts.
    pub fn refresh_staleness(&self) -> Result<usize, TrunkError> {
        tauri::async_runtime::block_on(refresh_thread_staleness(
            self.app
                .state::<trunk_lib::activity::ActivityState>()
                .acquire()
                .unwrap(),
            self.ctx.path().to_string(),
            self.app.handle().clone(),
        ))
    }

    /// The narrower pass a refs-only change starts while the tab is on screen.
    pub fn refresh_ref_staleness(&self) -> Result<usize, TrunkError> {
        tauri::async_runtime::block_on(refresh_thread_ref_staleness(
            self.app
                .state::<trunk_lib::activity::ActivityState>()
                .acquire()
                .unwrap(),
            self.ctx.path().to_string(),
            self.app.handle().clone(),
        ))
    }

    /// Hide `full_ref` in the graph, as the sidebar's eye does, before the next
    /// publication.
    pub fn hide_ref(&self, full_ref: &str) {
        let visibility = self.app.state::<RefVisibilityState>();
        let mut hidden = visibility.get(self.ctx.path());
        hidden.hidden_refs.insert(full_ref.to_string());

        visibility.set(self.ctx.path().to_string(), hidden);
    }

    /// Takes the repository out of the open set, the state `open_repo` is in
    /// when it publishes a repository's first graph, before registering it.
    pub fn unregister(&self) {
        self.app.state::<RepoState>().forget(self.ctx.path());
    }

    /// The graph the app has published for this repository now.
    pub fn published_graph(&self) -> trunk_git::graph_input::GraphSnapshot {
        self.app
            .state::<CommitCache>()
            .snapshot(self.ctx.path())
            .unwrap()
    }

    /// A follow decided against `published`, the way a task started by an earlier
    /// publication or recheck runs once a newer graph has been published.
    pub fn follow_against(
        &self,
        store: &reviewdb::Store,
        published: &trunk_git::graph_input::GraphSnapshot,
    ) -> usize {
        let canonical = self.ctx.repo_path().canonicalize().unwrap();

        follow_rewritten_commits(
            store,
            &canonical,
            self.ctx.path(),
            Some(published),
            &self.app.state::<CommitCache>(),
        )
        .unwrap()
    }

    /// Block until the work the app started on its own, such as the follow a
    /// publication starts, has finished, its announcement included.
    ///
    /// Receiving that announcement is not enough: a listener runs inside the
    /// emit, and an emit made while another is still calling its listeners is
    /// queued until that one ends, so a test that acts on the first wake can
    /// miss the announcement of what it does next. The update drain waits for
    /// every admitted worker, so this drains and reopens.
    pub fn wait_for_background_work(&self) {
        let activity = self.app.state::<trunk_lib::activity::ActivityState>();
        let token = activity.begin_drain().unwrap();
        activity.wait_for_preparation(&token).unwrap();
        activity.cancel_prepare(&token).unwrap();
    }

    /// Each later `reviews-changed`, for a test that blocks until work the app
    /// started on its own has announced itself.
    pub fn reviews_changed_events(&self) -> Receiver<()> {
        let (tx, rx) = mpsc::channel();
        self.app.listen("reviews-changed", move |_| {
            let _ = tx.send(());
        });

        rx
    }

    pub fn fired_reviews_changed(&self) -> bool {
        *self.fired.lock().unwrap()
    }

    /// Clears the fired flag, so a test can isolate whether a later command
    /// fires the event, separate from setup that fired it already.
    pub fn reset_fired(&self) {
        *self.fired.lock().unwrap() = false;
    }
}
