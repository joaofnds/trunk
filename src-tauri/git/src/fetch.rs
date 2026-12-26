use std::path::{Path, PathBuf};

use git2::{Config, Repository};

use crate::error::TrunkError;
use crate::operation::mid_operation::is_mid_operation;
use crate::remote_name::RemoteName;
use crate::repository::shared_directory;
use crate::setting;

/// # Errors
/// Returns a repository or configuration read error.
pub fn applicable_remotes(repo: &Repository) -> Result<Vec<RemoteName>, TrunkError> {
    let config = repo.config()?;
    let mut names = Vec::new();
    for name in &repo.remotes()? {
        if let Some(name) = name?
            && setting::boolean(&config, &format!("remote.{name}.skipFetchAll"))? != Some(true)
        {
            names.push(RemoteName(name.to_owned()));
        }
    }
    Ok(names)
}

pub struct FetchPreflight {
    pub common: PathBuf,
    pub remotes: Vec<RemoteToCheck>,
    pub clean: bool,
}

pub struct RemoteToCheck {
    pub name: RemoteName,
    /// Every ref a fetch from it writes is Trunk's copy of one there, so a copy whose
    /// original is gone can go too.
    pub writes_only_copies: bool,
}

/// Leaves out a remote whose fetch writes the user's own branches, as a mirror's does,
/// since it would drop the commits they have not pushed.
///
/// # Errors
/// Returns a repository, index, configuration or shared-directory read error.
pub fn preflight(path: &Path) -> Result<FetchPreflight, TrunkError> {
    let repo = Repository::open(path)?;
    let config = repo.config()?;
    let mut remotes = Vec::new();
    for name in applicable_remotes(&repo)? {
        let written = refs_written(&config, &name)?;
        if written.iter().any(|refs| may_be_a_branch(refs)) {
            continue;
        }

        remotes.push(RemoteToCheck {
            name,
            writes_only_copies: written.iter().all(|refs| refs.starts_with("refs/remotes/")),
        });
    }

    Ok(FetchPreflight {
        common: shared_directory(&repo)?,
        remotes,
        clean: !is_mid_operation(&repo)?,
    })
}

/// The right side of each of the remote's fetch refspecs, a ref or a pattern of them.
fn refs_written(config: &Config, remote: &RemoteName) -> Result<Vec<String>, git2::Error> {
    let mut refspecs = config.multivar(&format!("remote.{remote}.fetch"), None)?;
    let mut written = Vec::new();
    while let Some(refspec) = refspecs.next() {
        if let Some((_, refs)) = setting::value_of(refspec?)?.split_once(':')
            && !refs.is_empty()
        {
            written.push(refs.to_owned());
        }
    }

    Ok(written)
}

/// Git takes a name outside `refs/` for a branch, with few exceptions.
fn may_be_a_branch(refs: &str) -> bool {
    const BRANCHES: &str = "refs/heads/";
    let before_the_star = refs.split('*').next().unwrap_or(refs);

    !refs.starts_with("refs/")
        || before_the_star.starts_with(BRANCHES)
        || BRANCHES.starts_with(before_the_star)
}

#[cfg(test)]
mod tests;
