use std::collections::BTreeSet;

use git2::{Direction, Repository};

use super::{fetch_error, unsupported};
use crate::error::TrunkError;

pub(super) fn effective_refspecs(
    configured: &git2::Remote<'_>,
) -> Result<(Vec<String>, bool), TrunkError> {
    let mut adjusted = false;
    let mut specs = Vec::new();
    for spec in &configured.fetch_refspecs().map_err(fetch_error)? {
        let spec = spec
            .map_err(fetch_error)?
            .ok_or_else(|| unsupported("fetch refspec is not UTF-8"))?;
        let outside_heads_and_tags = spec.split_once(':').is_some_and(|(_, destination)| {
            !destination.is_empty()
                && !destination.starts_with("refs/heads/")
                && !destination.starts_with("refs/tags/")
        });
        if !spec.starts_with('+') && outside_heads_and_tags {
            // Git allows non-fast-forward updates outside heads and tags.
            // libgit2 otherwise silently skips them; preserve Git's rule.
            adjusted = true;
            specs.push(format!("+{spec}"));
        } else {
            specs.push(spec.into());
        }
    }
    Ok((specs, adjusted))
}

pub(super) struct RefUpdates {
    pub(super) protected: BTreeSet<String>,
    pub(super) specs: BTreeSet<String>,
    pub(super) refusal: Option<TrunkError>,
}

impl RefUpdates {
    fn add(
        &mut self,
        repo: &Repository,
        source: &str,
        destination: &str,
        oid: git2::Oid,
        forced: bool,
        collect_specs: bool,
    ) {
        let spec = match check_ref_update(repo, destination, oid, forced) {
            Ok(()) => {
                if !collect_specs {
                    return;
                }
                let force = forced
                    || (!destination.starts_with("refs/heads/")
                        && !destination.starts_with("refs/tags/"));
                format!("{}{source}:{destination}", if force { "+" } else { "" })
            }
            Err(error) => {
                self.protected.insert(destination.into());
                self.refusal.get_or_insert(error);
                if !collect_specs {
                    return;
                }
                // Source-only specs retain native FETCH_HEAD metadata while
                // giving the anonymous remote no forbidden ref to update.
                source.to_owned()
            }
        };
        self.specs.insert(spec);
    }
}

fn refspec_has_destination(spec: &git2::Refspec<'_>) -> bool {
    // git2 0.21 unwraps a null native destination in dst()/dst_bytes() for
    // source-only specs. The original string distinguishes them safely.
    spec.bytes()
        .splitn(2, |byte| *byte == b':')
        .nth(1)
        .is_some_and(|destination| !destination.is_empty())
}

#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
pub(super) fn ref_updates(
    repo: &Repository,
    remote: &git2::Remote<'_>,
    configured: &git2::Remote<'_>,
    collect_specs: bool,
) -> Result<RefUpdates, TrunkError> {
    let mut updates = RefUpdates {
        protected: BTreeSet::new(),
        specs: BTreeSet::new(),
        refusal: None,
    };
    for spec in configured
        .refspecs()
        .filter(|spec| spec.direction() == Direction::Fetch)
    {
        let source = spec.src().map_err(fetch_error)?;
        if let Ok(oid) = git2::Oid::from_str(source) {
            if refspec_has_destination(&spec) {
                updates.add(
                    repo,
                    source,
                    spec.dst().map_err(fetch_error)?,
                    oid,
                    spec.is_force(),
                    collect_specs,
                );
            } else if collect_specs {
                updates.specs.insert(source.into());
            }
        }
    }
    for head in remote.list().map_err(fetch_error)? {
        let name = head.name();
        if name.ends_with("^{}") || !git2::Reference::is_valid_name(name) {
            continue;
        }
        if name.starts_with("refs/tags/") {
            let forced = configured.refspecs().any(|spec| {
                spec.direction() == Direction::Fetch
                    && spec.is_force()
                    && spec.src_matches(name)
                    && spec.transform(name).is_ok_and(|destination| {
                        destination
                            .as_str()
                            .is_ok_and(|destination| destination == name)
                    })
            });
            updates.add(repo, name, name, head.oid(), forced, collect_specs);
        }
        for spec in configured
            .refspecs()
            .filter(|spec| spec.direction() == Direction::Fetch && spec.src_matches(name))
        {
            if refspec_has_destination(&spec) {
                let destination = spec.transform(name).map_err(fetch_error)?;
                updates.add(
                    repo,
                    name,
                    destination.as_str().map_err(fetch_error)?,
                    head.oid(),
                    spec.is_force(),
                    collect_specs,
                );
            } else if collect_specs {
                updates.specs.insert(name.into());
            }
        }
    }
    Ok(updates)
}

pub(super) fn prune_guarded(
    repo: &Repository,
    remote: &git2::Remote<'_>,
    configured: &git2::Remote<'_>,
    protected: &BTreeSet<String>,
) -> Result<(), TrunkError> {
    // Native prune matches each destination to a named advertisement. Raw OID
    // sources therefore look absent even after download. Match the same
    // configured scopes, retaining raw-OID and explicitly refused destinations.
    let advertised = remote
        .list()
        .map_err(fetch_error)?
        .iter()
        .map(git2::RemoteHead::name)
        .collect::<BTreeSet<_>>();
    for reference in repo.references().map_err(fetch_error)? {
        let mut reference = reference.map_err(fetch_error)?;
        if reference.symbolic_target().map_err(fetch_error)?.is_some() {
            continue;
        }
        let name = reference.name().map_err(fetch_error)?;
        if protected.contains(name) {
            continue;
        }
        let mut candidate = false;
        let mut retained = false;
        for spec in configured.refspecs().filter(|spec| {
            spec.direction() == Direction::Fetch
                && refspec_has_destination(spec)
                && spec.dst_matches(name)
        }) {
            candidate = true;
            let source = spec.rtransform(name).map_err(fetch_error)?;
            let source = source.as_str().map_err(fetch_error)?;
            if git2::Oid::from_str(source).is_ok() || advertised.contains(source) {
                retained = true;
                break;
            }
        }
        if candidate && !retained {
            reference.delete().map_err(fetch_error)?;
        }
    }
    Ok(())
}

fn check_ref_update(
    repo: &Repository,
    destination: &str,
    next: git2::Oid,
    forced: bool,
) -> Result<(), TrunkError> {
    if destination.starts_with("refs/heads/") && repo.find_commit(next).is_err() {
        return Err(TrunkError::new(
            "fetch_invalid_destination",
            "a local branch fetch destination must point to a commit",
        ));
    }
    let current = match repo.refname_to_id(destination) {
        Ok(current) => current,
        Err(error) if error.code() == git2::ErrorCode::NotFound => return Ok(()),
        Err(error) => return Err(fetch_error(error)),
    };
    if current == next || forced {
        return Ok(());
    }
    if destination.starts_with("refs/tags/") {
        return Err(TrunkError::new(
            "fetch_tag_conflict",
            "a remote tag changed; its configured refspec does not allow replacing the local tag",
        ));
    }
    if destination.starts_with("refs/heads/")
        && !repo
            .graph_descendant_of(next, current)
            .map_err(fetch_error)?
    {
        return Err(TrunkError::new(
            "git_not_fast_forward",
            "the configured refspec does not allow rewinding its local branch destination",
        ));
    }
    Ok(())
}

pub(super) fn record_remote_head(
    repo: &Repository,
    remote: &git2::Remote<'_>,
    configured: &git2::Remote<'_>,
    name: &str,
) -> Result<(), TrunkError> {
    let head_name = format!("refs/remotes/{name}/HEAD");
    match repo.find_reference(&head_name) {
        Ok(_) => return Ok(()),
        Err(error) if error.code() == git2::ErrorCode::NotFound => {}
        Err(error) => return Err(fetch_error(error)),
    }
    let Ok(default_branch) = remote.default_branch() else {
        return Ok(());
    };
    let Ok(default_branch) = default_branch.as_str() else {
        return Err(unsupported("remote HEAD is not UTF-8"));
    };
    for spec in configured
        .refspecs()
        .filter(|spec| spec.direction() == Direction::Fetch)
    {
        if !spec.src_matches(default_branch) {
            continue;
        }
        let destination = spec.transform(default_branch).map_err(fetch_error)?;
        let Ok(destination) = destination.as_str() else {
            return Err(unsupported("fetch destination is not UTF-8"));
        };
        if destination.starts_with(&format!("refs/remotes/{name}/"))
            && repo.find_reference(destination).is_ok()
        {
            repo.reference_symbolic(&head_name, destination, false, "fetch: remote HEAD")
                .map_err(fetch_error)?;
            break;
        }
    }
    Ok(())
}
