//! Repository discovery and id resolution for the review verbs.
//!
//! Finds the canonical repo root the store keys by, and resolves a user-typed
//! id against the rows the CLI may serve, those visible to the agent.

use std::path::PathBuf;
use trunk_git::error::{Code, TrunkError};

/// The canonical repo path the store keys by: `--repo` or the working
/// directory, resolved to the repo's workdir root through the same
/// `std::fs::canonicalize` the app uses. A symlinked or subdirectory
/// invocation must land on the app's exact key.
#[expect(
    clippy::disallowed_methods,
    reason = "a command line means the repository of the folder it runs in"
)]
pub(crate) fn discover_repo(repo: Option<PathBuf>) -> Result<PathBuf, TrunkError> {
    let start = match repo {
        Some(path) => path,
        None => std::env::current_dir().map_err(|e| TrunkError::new(Code::Io, e.to_string()))?,
    };

    let discovered = git2::Repository::discover(&start)?;
    let workdir = discovered
        .workdir()
        .ok_or_else(|| TrunkError::new(Code::BareRepo, "bare repositories hold no reviews"))?;

    std::fs::canonicalize(workdir).map_err(|e| TrunkError::new(Code::Io, e.to_string()))
}

/// Resolve `raw` against the *threads* visible to the agent in this repo, with
/// the same exact-or-unique-prefix rule and the same no-leak posture as
/// `visible_review`: a held, unsent or archived thread answers as missing.
pub(crate) fn visible_thread(
    store: &trunk_review::reviewdb::Store,
    canonical: &std::path::Path,
    raw: &str,
) -> Result<trunk_review::reviewdb::threads::Thread, TrunkError> {
    use trunk_review::reviewdb::threads;

    let candidates: Vec<threads::Thread> = store.read(|conn| {
        let mut all = Vec::new();
        for review in trunk_review::reviewdb::reviews::list(conn, canonical)? {
            if review.visible_to_agent {
                all.extend(threads::list_for_review(
                    conn,
                    &review.id,
                    trunk_review::types::Channel::Agent,
                )?);
            }
        }
        Ok(all)
    })?;

    resolve_unique(candidates, |t| &t.id, raw, "thread")
}

/// Resolve `raw` against this repo's reviews *visible to the agent* only: exact id, or a
/// prefix matching exactly one. Anything else, whether missing, unsent, archived,
/// or another repo's, answers with one identical `not_found`, and ambiguity is
/// judged after the visibility filter, so a hidden review's existence
/// never leaks, not even through a prefix collision.
pub(crate) fn visible_review(
    store: &trunk_review::reviewdb::Store,
    canonical: &std::path::Path,
    raw: &str,
) -> Result<trunk_review::reviewdb::reviews::Review, TrunkError> {
    let visible: Vec<trunk_review::reviewdb::reviews::Review> = store
        .read(|conn| trunk_review::reviewdb::reviews::list(conn, canonical))?
        .into_iter()
        .filter(|review| review.visible_to_agent)
        .collect();

    resolve_unique(visible, |r| &r.id, raw, "review")
}

/// Exact id, or a prefix matching exactly one candidate (Crockford
/// normalization, like the app's `ids::resolve_prefix`). The candidate list
/// is already scoped and filtered by the caller, so ambiguity and misses are
/// judged only over what the CLI may serve. That scoping is what keeps a
/// hidden review from leaking even through a prefix collision.
pub(crate) fn resolve_unique<T>(
    candidates: Vec<T>,
    id_of: impl Fn(&T) -> &str,
    raw: &str,
    noun: &str,
) -> Result<T, TrunkError> {
    let needle = trunk_review::reviewdb::ids::normalize(raw);

    let mut matches: Vec<T> = candidates
        .into_iter()
        .filter(|c| !needle.is_empty() && id_of(c).starts_with(&needle))
        .collect();
    if let Some(exact) = matches.iter().position(|c| id_of(c) == needle) {
        return Ok(matches.swap_remove(exact));
    }

    match matches.len() {
        1 => Ok(matches.pop().expect("len checked")),
        0 => Err(TrunkError::new(
            Code::NotFound,
            format!("no {noun} with id {raw}"),
        )),
        _ => Err(TrunkError::new(
            Code::AmbiguousId,
            format!(
                "id `{raw}` matches {}",
                matches
                    .iter()
                    .map(|c| id_of(c).to_string())
                    .collect::<Vec<_>>()
                    .join(" and ")
            ),
        )),
    }
}

#[cfg(test)]
mod tests;
