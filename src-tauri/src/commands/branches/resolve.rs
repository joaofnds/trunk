use std::collections::HashMap;

use tauri::State;
use trunk_git::error::{Code, TrunkError};

use super::on_repository;
use crate::state::{OpenRepos, RepoState};

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn resolve_ref(
    activity: crate::activity::Activity,
    path: String,
    ref_name: String,
    state: State<'_, RepoState>,
) -> Result<String, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        resolve_ref_inner(&path, &ref_name, repos)
    })
    .await
}

/// The commit oid `ref_name` resolves to.
///
/// Separated from the command wrapper so a test can call it directly.
///
/// # Errors
///
/// Returns `not_open` when `path` names no open repository, and the git error when
/// `ref_name` does not resolve or does not peel to a commit.
pub fn resolve_ref_inner(
    path: &str,
    ref_name: &str,
    state_map: &OpenRepos,
) -> Result<String, TrunkError> {
    let repo = state_map.open(path)?;
    let obj = repo.revparse_single(ref_name).map_err(TrunkError::from)?;
    let commit = obj.peel_to_commit().map_err(TrunkError::from)?;
    Ok(commit.id().to_string())
}

/// # Errors
///
/// Returns the failure, whose code the frontend branches on.
#[tauri::command]
pub async fn resolve_commit_hashes(
    activity: crate::activity::Activity,
    path: String,
    hashes: Vec<String>,
    state: State<'_, RepoState>,
) -> Result<HashMap<String, String>, TrunkError> {
    on_repository::read(&activity, &state, move |repos| {
        resolve_commit_hashes_inner(&path, &hashes, repos)
    })
    .await
}

/// Resolve unambiguous object ID prefixes that identify commits in this repo.
///
/// # Errors
///
/// Returns `not_open` for an unopened repo, `too_many_hashes` for an oversized
/// batch, or a Git error if the repository or object database cannot be opened.
pub fn resolve_commit_hashes_inner(
    path: &str,
    hashes: &[String],
    state_map: &OpenRepos,
) -> Result<HashMap<String, String>, TrunkError> {
    const MAX_HASHES: usize = 128;
    let repo = state_map.open(path)?;
    if hashes.len() > MAX_HASHES {
        return Err(TrunkError::new(
            Code::TooManyHashes,
            format!("Resolve at most {MAX_HASHES} commit hashes per request"),
        ));
    }
    let odb = repo.odb()?;
    let mut resolved = HashMap::new();
    for hash in hashes {
        if hash.len() < 4 {
            continue;
        }
        let Ok(prefix) = git2::Oid::from_str(hash) else {
            continue;
        };

        // Inspect the type without loading the contents of a matching blob or commit.
        let object = odb
            .exists_prefix(prefix, hash.len())
            .and_then(|oid| odb.read_header(oid).map(|(_, kind)| (oid, kind)));
        match object {
            Ok((oid, git2::ObjectType::Commit)) => {
                resolved.insert(hash.clone(), oid.to_string());
            }
            Ok(_) => {}
            Err(err)
                if matches!(
                    err.code(),
                    git2::ErrorCode::NotFound | git2::ErrorCode::Ambiguous
                ) => {}
            Err(err) => eprintln!("could not resolve commit hash {hash}: {err}"),
        }
    }
    Ok(resolved)
}
