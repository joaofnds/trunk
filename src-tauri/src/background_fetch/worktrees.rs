use std::collections::HashMap;
use std::path::{Path, PathBuf};

use tauri::Runtime;
use trunk_git::error::{Code, TrunkError};
use trunk_git::repository::shared_directory;

use super::FetchContext;
use super::report::FetchReport;
use crate::repo_changed::{announce_reconciled, announce_unreconciled};
use crate::repo_path::RepoPath;
use crate::state::{GraphRebuild, OpenRepo, OpenRepos, PublishedGraphs, SessionId};

pub(super) struct OpenWorktrees {
    pub(super) repositories: OpenRepos,
    sessions: HashMap<RepoPath, SessionId>,
}

impl OpenWorktrees {
    pub(super) fn now(repositories: OpenRepos, cache: &PublishedGraphs) -> Self {
        let sessions = repositories
            .locations()
            .filter_map(|(key, _)| cache.session_id(key).map(|id| (key.clone(), id)))
            .collect();

        Self {
            repositories,
            sessions,
        }
    }

    /// Runs after a fetch that failed partway too, since it may have moved some refs.
    pub(super) async fn reconcile<R: Runtime>(
        self,
        common: PathBuf,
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
                announce_unreconciled(context.app, path, *id);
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
            announce_reconciled(context.app, &path, id, &reconciled);
            report.count_reconciled(&reconciled);
        }
    }
}

fn sharing(
    repositories: &OpenRepos,
    common: &Path,
) -> Vec<(RepoPath, Result<OpenRepo, TrunkError>)> {
    repositories
        .repositories()
        .filter_map(|(path, repository)| {
            let shares = match shares(repository, common) {
                Ok(false) => return None,
                Ok(true) => Ok(repository.clone()),
                Err(error) => Err(error),
            };
            Some((path.clone(), shares))
        })
        .collect()
}

fn shares(repository: &OpenRepo, common: &Path) -> Result<bool, TrunkError> {
    let repo = git2::Repository::open(repository.location())?;

    Ok(shared_directory(&repo)? == common)
}
