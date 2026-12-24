use std::collections::BTreeSet;

use git2::{Refspec, Remote, Repository};

use super::configured::Configured;
use super::{fetch_error, unsupported};
use crate::error::{Code, TrunkError};

/// What a fetch would do to the refs of this repository.
#[derive(Default)]
pub(super) struct RefUpdates {
    pub(super) protected: BTreeSet<String>,
    /// Refspecs that fetch everything but the refused destinations.
    pub(super) specs: BTreeSet<String>,
    pub(super) refusal: Option<TrunkError>,
}

/// What the remote has at `source`, on its way to the local ref `destination`.
struct RefUpdate<'a> {
    source: &'a str,
    destination: &'a str,
    oid: git2::Oid,
    forced: bool,
}

impl RefUpdates {
    fn add(
        &mut self,
        repo: &Repository,
        RefUpdate {
            source,
            destination,
            oid,
            forced,
        }: RefUpdate<'_>,
    ) {
        let spec = match check_ref_update(repo, destination, oid, forced) {
            Ok(()) => {
                let force = forced
                    || (!destination.starts_with("refs/heads/")
                        && !destination.starts_with("refs/tags/"));
                format!("{}{source}:{destination}", if force { "+" } else { "" })
            }
            Err(error) => {
                self.protected.insert(destination.into());
                self.refusal.get_or_insert(error);
                // Source-only specs retain native FETCH_HEAD metadata while
                // giving the anonymous remote no forbidden ref to update.
                source.to_owned()
            }
        };
        self.specs.insert(spec);
    }

    fn add_object_id(
        &mut self,
        repo: &Repository,
        spec: &Refspec<'_>,
        source: &str,
        oid: git2::Oid,
    ) -> Result<(), TrunkError> {
        if refspec_has_destination(spec) {
            let destination = spec.dst().map_err(fetch_error)?;
            self.add(
                repo,
                RefUpdate {
                    source,
                    destination,
                    oid,
                    forced: spec.is_force(),
                },
            );
        } else {
            self.specs.insert(source.into());
        }
        Ok(())
    }

    fn add_advertised(
        &mut self,
        repo: &Repository,
        spec: &Refspec<'_>,
        name: &str,
        oid: git2::Oid,
    ) -> Result<(), TrunkError> {
        if refspec_has_destination(spec) {
            let destination = spec.transform(name).map_err(fetch_error)?;
            let destination = destination.as_str().map_err(fetch_error)?;
            self.add(
                repo,
                RefUpdate {
                    source: name,
                    destination,
                    oid,
                    forced: spec.is_force(),
                },
            );
        } else {
            self.specs.insert(name.into());
        }
        Ok(())
    }
}

fn refspec_has_destination(spec: &Refspec<'_>) -> bool {
    // git2 0.21 unwraps a null native destination in dst()/dst_bytes() for
    // source-only specs. The original string distinguishes them safely.
    spec.bytes()
        .splitn(2, |byte| *byte == b':')
        .nth(1)
        .is_some_and(|destination| !destination.is_empty())
}

pub(super) fn ref_updates(
    repo: &Repository,
    remote: &Remote<'_>,
    configured: &Configured<'_>,
) -> Result<RefUpdates, TrunkError> {
    let mut updates = RefUpdates::default();
    for spec in configured.fetch_specs() {
        let source = spec.src().map_err(fetch_error)?;
        if let Ok(oid) = git2::Oid::from_str(source) {
            updates.add_object_id(repo, &spec, source, oid)?;
        }
    }
    for head in remote.list().map_err(fetch_error)? {
        let name = head.name();
        if name.ends_with("^{}") || !git2::Reference::is_valid_name(name) {
            continue;
        }

        if name.starts_with("refs/tags/") {
            updates.add(
                repo,
                RefUpdate {
                    source: name,
                    destination: name,
                    oid: head.oid(),
                    forced: configured.replaces_the_same_tag(name),
                },
            );
        }
        for spec in configured
            .fetch_specs()
            .filter(|spec| spec.src_matches(name))
        {
            updates.add_advertised(repo, &spec, name, head.oid())?;
        }
    }
    Ok(updates)
}

pub(super) fn prune_guarded(
    repo: &Repository,
    remote: &Remote<'_>,
    configured: &Configured<'_>,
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
        for spec in configured
            .fetch_specs()
            .filter(|spec| refspec_has_destination(spec) && spec.dst_matches(name))
        {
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
            Code::FetchInvalidDestination,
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
            Code::FetchTagConflict,
            "a remote tag changed; its configured refspec does not allow replacing the local tag",
        ));
    }
    if destination.starts_with("refs/heads/")
        && !repo
            .graph_descendant_of(next, current)
            .map_err(fetch_error)?
    {
        return Err(TrunkError::new(
            Code::GitNotFastForward,
            "the configured refspec does not allow rewinding its local branch destination",
        ));
    }
    Ok(())
}

pub(super) fn record_remote_head(
    repo: &Repository,
    remote: &Remote<'_>,
    configured: &Configured<'_>,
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
        .fetch_specs()
        .filter(|spec| spec.src_matches(default_branch))
    {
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
