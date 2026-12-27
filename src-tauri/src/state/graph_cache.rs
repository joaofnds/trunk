use std::collections::{HashMap, HashSet};

use trunk_git::error::{Code, TrunkError};
use trunk_git::graph_input::GraphSnapshot;

use super::graph_revision::GraphRevision;
use super::session_id::SessionId;
use crate::ref_state::RefState;
use crate::repo_path::RepoPath;

#[derive(Clone, Debug, Default)]
pub struct GraphCache {
    repositories: HashMap<RepoPath, RepositoryGraph>,
    closed: HashSet<RepoPath>,
    sequence: u64,
}

#[derive(Clone, Debug)]
struct RepositoryGraph {
    session: SessionId,
    /// The newest write begun, which an older one gives way to.
    generation: u64,
    input_epoch: u64,
    published: Option<PublishedGraph>,
}

#[derive(Clone, Debug)]
pub(super) struct PublishedGraph {
    pub(super) graph: GraphSnapshot,
    pub(super) revision: GraphRevision,
    /// The refs the graph was captured from, when they held still for the capture.
    refs: Option<RefState>,
    /// Whether the watcher has reported nothing since `refs` were read.
    pub(super) checked: bool,
}

impl PublishedGraph {
    pub(super) fn checked_refs(&self) -> Option<&RefState> {
        self.refs.as_ref().filter(|_| self.checked)
    }

    pub(super) const fn captured_refs(&self) -> Option<&RefState> {
        self.refs.as_ref()
    }
}

pub(super) struct Publication {
    pub(super) graph: GraphSnapshot,
    pub(super) replaced_history: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct GraphTicket {
    session: SessionId,
    generation: u64,
    input_epoch: u64,
    require_fresh: bool,
}

impl GraphTicket {
    pub(super) const fn requiring_fresh(self) -> Self {
        Self {
            require_fresh: true,
            ..self
        }
    }
}

impl GraphCache {
    #[must_use]
    pub fn get(&self, path: &RepoPath) -> Option<&GraphSnapshot> {
        self.published(path).map(|published| &published.graph)
    }

    #[cfg(feature = "test-util")]
    pub fn seed(&mut self, path: &RepoPath, snapshot: GraphSnapshot) {
        self.insert(path, snapshot);
    }

    pub(super) fn published(&self, path: &RepoPath) -> Option<&PublishedGraph> {
        self.repositories.get(path)?.published.as_ref()
    }

    pub(super) fn session(&self, path: &RepoPath) -> Option<SessionId> {
        self.repositories.get(path).map(|open| open.session)
    }

    pub(super) fn require_session(
        &self,
        path: &RepoPath,
        session: SessionId,
    ) -> Result<(), TrunkError> {
        if self.session(path) == Some(session) {
            Ok(())
        } else {
            Err(TrunkError::new(Code::NotOpen, "Repository session closed"))
        }
    }

    pub(super) fn require_latest(
        &self,
        path: &RepoPath,
        ticket: GraphTicket,
    ) -> Result<(), TrunkError> {
        self.require_session(path, ticket.session)?;
        if self.repositories[path].generation == ticket.generation {
            Ok(())
        } else {
            Err(superseded())
        }
    }

    pub(super) fn open_session(&mut self, path: &RepoPath) {
        self.closed.remove(path);
        self.repositories.remove(path);
        self.opening(path);
    }

    pub(super) fn forget(&mut self, path: &RepoPath) {
        self.repositories.remove(path);
        self.closed.insert(path.to_owned());
    }

    pub(super) fn capture_session(&mut self, path: &RepoPath) -> Result<SessionId, TrunkError> {
        self.refuse_closed(path)?;
        Ok(self.opening(path).session)
    }

    pub(super) fn begin(&mut self, path: &RepoPath) -> Result<GraphTicket, TrunkError> {
        self.refuse_closed(path)?;
        self.sequence += 1;
        let generation = self.sequence;
        let open = self.opening(path);
        open.generation = generation;

        Ok(GraphTicket {
            session: open.session,
            generation,
            input_epoch: open.input_epoch,
            require_fresh: false,
        })
    }

    pub(super) fn invalidate(&mut self, path: &RepoPath) {
        let Some(open) = self.repositories.get_mut(path) else {
            return;
        };

        self.sequence += 1;
        open.input_epoch = self.sequence;
        if let Some(published) = &mut open.published {
            published.checked = false;
        }
    }

    pub(super) fn publish(
        &mut self,
        path: &RepoPath,
        ticket: GraphTicket,
        snapshot: GraphSnapshot,
        refs: Option<RefState>,
    ) -> Result<Publication, TrunkError> {
        self.require_session(path, ticket.session)?;
        if self.require_latest(path, ticket).is_err() {
            let graph = self.get(path).cloned().ok_or_else(superseded)?;
            return Ok(Publication {
                graph,
                replaced_history: false,
            });
        }

        let changed_since = self.repositories[path].input_epoch != ticket.input_epoch;
        if ticket.require_fresh && changed_since {
            return Err(TrunkError::new(
                Code::GraphChanged,
                "Repository changed while refreshing its graph",
            ));
        }

        let current = self.published(path);
        let same_capture = current.filter(|shown| shown.graph.same_capture_as(&snapshot));
        let replaced_history = current.is_none_or(|shown| !shown.graph.same_history_as(&snapshot));
        let checked = refs.is_some() && !changed_since;
        let refs = refs.or_else(|| same_capture.and_then(|shown| shown.refs.clone()));

        let unchanged =
            same_capture.is_some_and(|shown| shown.graph.visibility() == snapshot.visibility());

        let published = if unchanged {
            self.opening(path).published.as_mut()
        } else {
            Some(self.insert(path, snapshot))
        };
        let published = published.expect("an unchanged graph is one already published");
        published.refs = refs;
        published.checked |= checked;
        Ok(Publication {
            graph: published.graph.clone(),
            replaced_history,
        })
    }

    pub(super) fn retain_current(
        &mut self,
        path: &RepoPath,
        ticket: GraphTicket,
    ) -> Result<GraphSnapshot, TrunkError> {
        self.require_session(path, ticket.session)?;
        if let Some(published) = &mut self.opening(path).published {
            published.checked = false;
        }
        if ticket.require_fresh {
            return Err(TrunkError::new(
                Code::GraphChanged,
                "Repository visibility changed while refreshing its graph",
            ));
        }

        self.get(path).cloned().ok_or_else(|| {
            TrunkError::new(
                Code::GraphChanged,
                "Repository changed while reading its first graph",
            )
        })
    }

    pub(super) fn insert(&mut self, path: &RepoPath, graph: GraphSnapshot) -> &mut PublishedGraph {
        self.sequence += 1;
        let generation = self.sequence;
        let open = self.opening(path);
        open.generation = generation;
        open.published.insert(PublishedGraph {
            graph,
            revision: GraphRevision(generation),
            refs: None,
            checked: false,
        })
    }

    fn refuse_closed(&self, path: &RepoPath) -> Result<(), TrunkError> {
        if self.closed.contains(path) {
            Err(TrunkError::new(Code::NotOpen, "Repository closed"))
        } else {
            Ok(())
        }
    }

    fn opening(&mut self, path: &RepoPath) -> &mut RepositoryGraph {
        let sequence = &mut self.sequence;
        self.repositories.entry(path.to_owned()).or_insert_with(|| {
            *sequence += 1;
            RepositoryGraph {
                session: SessionId(*sequence),
                generation: *sequence,
                input_epoch: 0,
                published: None,
            }
        })
    }
}

fn superseded() -> TrunkError {
    TrunkError::new(
        Code::GraphChanged,
        "A newer graph read superseded this result",
    )
}

#[cfg(test)]
mod tests;
