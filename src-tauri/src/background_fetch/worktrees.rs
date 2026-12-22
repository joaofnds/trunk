use std::collections::HashMap;

use tauri::{Emitter, Runtime};
use trunk_git::error::{Code, TrunkError};

use super::FetchContext;
use super::report::FetchReport;
use crate::state::{CommitCache, GraphRebuild, OpenRepo, OpenRepos};
use crate::watcher::RepoChanged;

/// The repositories open when a fetch began. One closed since is left alone, and so is one
/// opened again under the same path.
pub(super) struct OpenWorktrees {
    pub(super) repositories: OpenRepos,
    sessions: HashMap<String, u64>,
}

impl OpenWorktrees {
    pub(super) fn now(repositories: OpenRepos, cache: &CommitCache) -> Self {
        let sessions = repositories
            .locations()
            .filter_map(|(key, _)| cache.session_id(key).map(|id| (key.to_owned(), id)))
            .collect();

        Self {
            repositories,
            sessions,
        }
    }

    /// Bring the graph of every worktree sharing `common` up to date with the refs, after a
    /// fetch that failed partway too, since it may have moved some. Comparing the refs is
    /// cheap, and it folds the watcher's later notifications into this revision.
    pub(super) async fn reconcile<R: Runtime>(
        self,
        common: String,
        context: &FetchContext<'_, R>,
        report: &mut FetchReport,
    ) {
        let Self {
            repositories,
            sessions,
        } = self;
        let sharing = context
            .activity
            .spawn_blocking(move || sharing(&repositories, &common))
            .await;
        let Ok(sharing) = sharing else {
            report.graph_error = Some(Code::SpawnError);
            for (path, id) in &sessions {
                announce_unreconciled(context, path, *id);
            }
            return;
        };

        let rebuild =
            GraphRebuild::new(context.activity.clone(), context.cache, context.visibility);
        for (path, repository) in sharing {
            let Some(&id) = sessions.get(&path) else {
                continue;
            };
            if !context.session(&path, id).is_open() {
                continue;
            }

            let reconciled = match repository {
                Ok(repository) => {
                    rebuild
                        .reconcile_refs_in_session(path.clone(), repository, id)
                        .await
                }
                Err(error) => Err(error),
            };
            match reconciled {
                Ok(Some(graph)) => {
                    report.count_rebuild();
                    let change = RepoChanged::reconciled(path, &graph);
                    let _ = context.app.emit("repo-changed", change);
                }
                Ok(None) => {}
                Err(error) if error.code == Code::NotOpen => {}
                Err(error) => {
                    report.graph_error = Some(error.code);
                    announce_unreconciled(context, &path, id);
                }
            }
        }
    }
}

/// Have the window read the whole repository again, since its graph may be behind the refs.
fn announce_unreconciled<R: Runtime>(context: &FetchContext<'_, R>, path: &str, id: u64) {
    if context.session(path, id).is_open() {
        let _ = context
            .app
            .emit("repo-changed", RepoChanged::whole_repo(path));
    }
}

fn sharing(repositories: &OpenRepos, common: &str) -> Vec<(String, Result<OpenRepo, TrunkError>)> {
    repositories
        .repositories()
        .filter_map(|(path, repository)| {
            let shares = match shares(repository, common) {
                Ok(false) => return None,
                Ok(true) => Ok(repository.clone()),
                Err(error) => Err(error),
            };
            Some((path.to_owned(), shares))
        })
        .collect()
}

fn shares(repository: &OpenRepo, common: &str) -> Result<bool, TrunkError> {
    let directory = git2::Repository::open(repository.location())?
        .commondir()
        .canonicalize()
        .map_err(|_| TrunkError::new(Code::GitError, "Shared Git directory is unavailable"))?;

    Ok(directory.to_string_lossy() == common)
}
