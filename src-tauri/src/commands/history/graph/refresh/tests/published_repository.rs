use trunk_git::test_repo::{by, commit_files_as, head_commit};

use crate::commands::history::fixture::activity;
use crate::commands::history::graph::refresh::{Shown, refresh_graph_in_session};
use crate::commands::history::graph::{GraphResponse, PAGE};
use crate::repo_path::RepoPath;
use crate::state::{
    GraphCache, GraphRebuild, GraphRevision, OpenRepos, PublishedGraphs, RefVisibilityState,
};

pub(super) struct PublishedRepository {
    directory: tempfile::TempDir,
    pub(super) root: git2::Oid,
    path: RepoPath,
    cache: PublishedGraphs,
    visibility: RefVisibilityState,
}

impl PublishedRepository {
    pub(super) fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let mut repo = git2::Repository::init(directory.path()).unwrap();
        let root = commit_twice(&repo);
        let path = RepoPath::from(directory.path().to_str().unwrap());
        let cache = PublishedGraphs::new(GraphCache::default());
        let visibility = RefVisibilityState::default();
        tauri::async_runtime::block_on(
            GraphRebuild::new(activity(), &cache, &visibility).rebuild(path.clone(), move || {
                crate::state::read_graph(&mut repo, &trunk_git::graph::CommitMemo::default())
            }),
        )
        .unwrap();

        Self {
            directory,
            root,
            path,
            cache,
            visibility,
        }
    }

    pub(super) fn open(&self) -> git2::Repository {
        git2::Repository::open(self.directory.path()).unwrap()
    }

    pub(super) fn save_a_file(&self) {
        std::fs::write(self.directory.path().join("edited.txt"), "saved").unwrap();
        self.cache.invalidate(&self.path);
    }

    pub(super) fn refresh(&self, shown: GraphRevision) -> Option<GraphResponse> {
        tauri::async_runtime::block_on(refresh_graph_in_session(
            &activity(),
            self.cache.session(&self.path).unwrap(),
            Shown {
                rows: PAGE,
                revision: shown,
            },
            OpenRepos::from_iter([(self.path.clone(), self.directory.path().to_owned())]),
            &self.cache,
            &self.visibility,
        ))
        .unwrap()
    }
}

fn commit_twice(repo: &git2::Repository) -> git2::Oid {
    commit_files_as(repo, &[], &by("Mia", 1_000), "root");
    let root = head_commit(repo);
    commit_files_as(repo, &[], &by("Mia", 1_000), "tip");

    root
}
