use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex};

use tauri::{App, Manager};
use trunk_git::commit_id::CommitId;
use trunk_git::diff_stat::DiffStat;
use trunk_git::graph_input::{CommitFacts, GraphSnapshot, GraphSource, RefVisibility};
use trunk_git::graph_layout::{RefLabel, RefType};
use trunk_git::oid_map::{OidMap, OidSet};
use trunk_git::placement::PlacementInput;

use crate::repo_path::fixture::REPO;
use crate::state::{
    CommitStatsCache, GraphCache, GraphRevision, OpenRepos, PublishedGraphs, RepoState, StatsCache,
};

pub(super) fn activity() -> crate::activity::Activity {
    crate::activity::ActivityState::default().acquire().unwrap()
}

pub(super) fn source_commit() -> CommitId {
    format!("{:040x}", 1).parse().unwrap()
}

pub(super) fn source() -> GraphSource {
    let oid = source_commit().oid();
    GraphSource {
        placement: PlacementInput {
            oids: vec![oid],
            parents: OidMap::from_iter([(oid, vec![])]),
            stashes: OidSet::default(),
            head_tip: Some(oid),
            tracked_upstream: None,
            worktree_dirty: false,
        },
        commits: OidMap::from_iter([(
            oid,
            Arc::new(CommitFacts {
                summary: "one".into(),
                body: None,
                author_name: "T".into(),
                author_email: "t@example.com".into(),
                author_timestamp: 1000,
            }),
        )]),
        refs: OidMap::from_iter([(
            oid,
            vec![RefLabel {
                name: "refs/heads/main".into(),
                short_name: "main".into(),
                ref_type: RefType::LocalBranch,
                is_head: true,
                color_index: 0,
            }],
        )]),
        stash_order: vec![],
    }
}

pub(super) fn cache() -> PublishedGraphs {
    let mut graphs = GraphCache::default();
    graphs.seed(
        &REPO,
        GraphSnapshot::new(source(), RefVisibility::default()),
    );

    PublishedGraphs::new(graphs)
}

pub(super) fn revision_of(cache: &PublishedGraphs) -> GraphRevision {
    cache.versioned(&REPO).unwrap().revision
}

pub(super) fn cache_with_commits(count: usize) -> PublishedGraphs {
    let mut graph = source();
    let oids: Vec<_> = (1..=count)
        .map(|number| git2::Oid::from_str(&format!("{number:040x}")).unwrap())
        .collect();
    graph.placement.oids.clone_from(&oids);
    graph.placement.parents = oids
        .iter()
        .enumerate()
        .map(|(index, oid)| (*oid, oids.get(index + 1).copied().into_iter().collect()))
        .collect();
    graph.commits = oids
        .iter()
        .enumerate()
        .map(|(index, oid)| {
            (
                *oid,
                Arc::new(CommitFacts {
                    summary: format!("commit {index}"),
                    body: None,
                    author_name: "T".into(),
                    author_email: "t@example.com".into(),
                    author_timestamp: 1000 - i64::try_from(index).unwrap(),
                }),
            )
        })
        .collect();

    let mut graphs = GraphCache::default();
    graphs.seed(&REPO, GraphSnapshot::new(graph, RefVisibility::default()));

    PublishedGraphs::new(graphs)
}

pub(super) fn stats(oid: CommitId) -> HashMap<CommitId, DiffStat> {
    HashMap::from([(
        oid,
        DiffStat {
            insertions: 7,
            deletions: 2,
            files_changed: 1,
        },
    )])
}

pub(super) struct HistoryFixture {
    pub(super) app: App<tauri::test::MockRuntime>,
    pub(super) oids: Vec<CommitId>,
}

impl HistoryFixture {
    pub(super) fn with_rows(depth: usize) -> Self {
        let cache = cache_with_commits(depth);
        let oids = cache
            .snapshot(&REPO)
            .unwrap()
            .layout()
            .commits
            .into_iter()
            .map(|row| row.oid)
            .collect::<Vec<_>>();
        let stored = CommitStatsCache(Mutex::new(StatsCache::default()));
        stored
            .0
            .lock()
            .unwrap()
            .extend(REPO.clone(), oids.iter().copied().flat_map(stats));

        let app = tauri::test::mock_app();
        app.manage(RepoState(Mutex::new(OpenRepos::default())));
        app.manage(cache);
        app.manage(stored);

        Self { app, oids }
    }

    pub(super) fn request(&self, offset: usize, count: usize) -> HashMap<CommitId, DiffStat> {
        tauri::async_runtime::block_on(super::commit_stats::get_commit_stats(
            activity(),
            REPO.clone(),
            offset,
            count,
            revision_of(&self.app.state()),
            self.app.state(),
            self.app.state(),
            self.app.state(),
        ))
        .unwrap()
    }

    pub(super) fn stats_for(&self, rows: Range<usize>) -> HashMap<CommitId, DiffStat> {
        self.oids[rows].iter().copied().flat_map(stats).collect()
    }
}
