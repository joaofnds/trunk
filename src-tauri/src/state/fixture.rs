use std::sync::{Arc, mpsc};

use trunk_git::error::TrunkError;
use trunk_git::graph::CommitMemo;
use trunk_git::graph_input::{CommitFacts, GraphSnapshot, GraphSource, RefVisibility};
use trunk_git::graph_layout::{RefLabel, RefType};
use trunk_git::oid_map::{OidMap, OidSet};
use trunk_git::placement::PlacementInput;

use super::graph_read::read_graph_with_capture;
use super::{GraphCache, GraphRead, GraphRebuild, PublishedGraphs, RefVisibilityState, read_graph};
use crate::ref_state::RefState;
use crate::repo_path::RepoPath;
use crate::repo_path::fixture::REPO;

pub(super) fn activity() -> crate::activity::Activity {
    crate::activity::ActivityState::default().acquire().unwrap()
}

pub(super) fn capture_repository() -> (tempfile::TempDir, git2::Repository) {
    let directory = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init(directory.path()).unwrap();
    let config = git2::Config::open(&repo.path().join("config")).unwrap();
    repo.set_config(&config).unwrap();
    let tree_oid = repo.treebuilder(None).unwrap().write().unwrap();
    let tree = repo.find_tree(tree_oid).unwrap();
    let signature = author(1_000);
    repo.commit(
        Some("refs/heads/main"),
        &signature,
        &signature,
        "initial",
        &tree,
        &[],
    )
    .unwrap();
    drop(tree);
    repo.set_head("refs/heads/main").unwrap();

    (directory, repo)
}

pub(super) fn oid(n: u8) -> git2::Oid {
    git2::Oid::from_str(&format!("{n:040x}")).expect("build a hex oid")
}

fn facts(summary: &str) -> Arc<CommitFacts> {
    Arc::new(CommitFacts {
        summary: summary.to_owned(),
        body: None,
        author_name: "T".to_owned(),
        author_email: "t@t.com".to_owned(),
        author_timestamp: 1000,
    })
}

/// Two unrelated roots: `main`'s tip, always visible, and a second commit only
/// `refs/heads/topic` reaches. Hiding `topic` leaves that second commit unreachable
/// while `main`'s stays, so a rebuild that actually applies visibility (not just
/// stores the value) drops exactly the one commit.
pub(super) fn two_root_source_with_topic_tip() -> GraphSource {
    let (main_tip, topic_tip) = (oid(1), oid(2));
    GraphSource {
        placement: PlacementInput {
            oids: vec![main_tip, topic_tip],
            parents: OidMap::from_iter([(main_tip, vec![]), (topic_tip, vec![])]),
            stashes: OidSet::default(),
            head_tip: Some(main_tip),
            tracked_upstream: None,
            worktree_dirty: false,
        },
        commits: OidMap::from_iter([
            (main_tip, facts("Main tip")),
            (topic_tip, facts("Topic tip")),
        ]),
        refs: OidMap::from_iter([
            (
                main_tip,
                vec![RefLabel {
                    name: "refs/heads/main".to_owned(),
                    short_name: "main".to_owned(),
                    ref_type: RefType::LocalBranch,
                    is_head: true,
                    color_index: 0,
                }],
            ),
            (
                topic_tip,
                vec![RefLabel {
                    name: "refs/heads/topic".to_owned(),
                    short_name: "topic".to_owned(),
                    ref_type: RefType::LocalBranch,
                    is_head: false,
                    color_index: 1,
                }],
            ),
        ]),
        stash_order: vec![],
    }
}

pub(super) fn refs_of_an_empty_repository() -> RefState {
    let directory = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init_bare(directory.path()).unwrap();

    RefState::read(&repo).unwrap()
}

/// What a capture of `source` answers when no ref moved under it.
pub(crate) fn read_undisturbed(source: GraphSource) -> GraphRead {
    let refs = refs_of_an_empty_repository();

    GraphRead::checked(source, &refs, refs.clone())
}

pub(super) fn tagged_graph(tag: &str) -> GraphSnapshot {
    let mut visibility = RefVisibility::default();
    visibility.hidden_refs.insert(format!("refs/tags/{tag}"));
    GraphSnapshot::new(GraphSource::default(), visibility)
}

pub(super) fn author(seconds: i64) -> git2::Signature<'static> {
    git2::Signature::new(
        "Fixture",
        "fixture@example.invalid",
        &git2::Time::new(seconds, 0),
    )
    .unwrap()
}

pub(super) fn cache_holding(graph: GraphSnapshot) -> PublishedGraphs {
    let cache = PublishedGraphs::new(GraphCache::default());
    cache.graphs.lock().unwrap().insert(&REPO, graph);
    cache
}

pub(super) fn cache_of(mut repo: git2::Repository, path: &RepoPath) -> PublishedGraphs {
    let cache = PublishedGraphs::new(GraphCache::default());
    tauri::async_runtime::block_on(
        GraphRebuild::new(activity(), &cache, &RefVisibilityState::default())
            .rebuild(path.to_owned(), move || {
                read_graph(&mut repo, &CommitMemo::default())
            }),
    )
    .unwrap();
    cache
}

pub(super) fn read_while_refs_move(mut repo: git2::Repository) -> Result<GraphRead, TrunkError> {
    let mut attempts = 0;
    let read = read_graph_with_capture(&mut repo, |repo| {
        attempts += 1;
        let source = trunk_git::graph::capture(repo)?;
        repo.reference(
            &format!("refs/heads/change-{attempts}"),
            repo.head()?.target().unwrap(),
            false,
            "fixture",
        )?;
        Ok(source)
    })?;

    assert_eq!(attempts, 3);
    Ok(read)
}

pub(super) struct HeldRebuild {
    resume: mpsc::Sender<()>,
    rebuild: std::thread::JoinHandle<Result<GraphSnapshot, TrunkError>>,
}

impl HeldRebuild {
    pub(super) fn start(
        cache: &Arc<PublishedGraphs>,
        visibility: &Arc<RefVisibilityState>,
        captured: GraphSource,
    ) -> Self {
        let cache = Arc::clone(cache);
        let visibility = Arc::clone(visibility);
        let (started, entered) = mpsc::channel();
        let (resume, resumed) = mpsc::channel();
        let rebuild = std::thread::spawn(move || {
            tauri::async_runtime::block_on(
                GraphRebuild::new(activity(), &cache, &visibility).rebuild(
                    REPO.clone(),
                    move || {
                        started.send(()).unwrap();
                        resumed.recv().unwrap();
                        Ok(read_undisturbed(captured))
                    },
                ),
            )
        });
        entered.recv().unwrap();

        Self { resume, rebuild }
    }

    pub(super) fn finish(self) -> Result<GraphSnapshot, TrunkError> {
        self.resume.send(()).unwrap();
        self.rebuild.join().unwrap()
    }
}
