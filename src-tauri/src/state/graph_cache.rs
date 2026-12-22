use std::collections::{HashMap, HashSet};

use trunk_git::error::{Code, TrunkError};
use trunk_git::graph_input::GraphSnapshot;

use crate::ref_state::RefState;

/// The cached graph for each open repository, keyed by the frontend's path.
///
/// A rebuild writes a whole graph rather than mutating one, so a reader either
/// sees the graph as it was or the graph as it now is, never a half-updated one.
#[derive(Clone, Debug, Default)]
pub struct GraphCache {
    repositories: HashMap<String, RepositoryGraph>,
    closed: HashSet<String>,
    sequence: u64,
}

/// One opening of a repository: the graph published for it, and what decides whether a
/// write that is still running may replace that graph.
#[derive(Clone, Debug)]
struct RepositoryGraph {
    session: u64,
    /// The newest write begun. An older one gives way to it.
    generation: u64,
    /// The last change on disk the watcher reported.
    input_epoch: u64,
    published: Option<PublishedGraph>,
}

#[derive(Clone, Debug)]
pub(super) struct PublishedGraph {
    pub(super) graph: GraphSnapshot,
    pub(super) revision: u64,
    /// The refs the graph was captured from, when they held still for the capture.
    refs: Option<RefState>,
    /// Whether the watcher has reported nothing since `refs` were read.
    pub(super) checked: bool,
}

impl PublishedGraph {
    /// The refs the graph still shows, which a change on disk withdraws.
    pub(super) fn checked_refs(&self) -> Option<&RefState> {
        self.refs.as_ref().filter(|_| self.checked)
    }

    pub(super) const fn captured_refs(&self) -> Option<&RefState> {
        self.refs.as_ref()
    }
}

/// The graph the cache holds once a write has run, whichever write put it there.
pub(super) struct Publication {
    pub(super) graph: GraphSnapshot,
    /// Whether this write gave the repository other commits than it had.
    pub(super) replaced_history: bool,
}

/// Leave to publish one graph, for the opening and the moment it was asked in.
#[derive(Clone, Copy)]
pub struct GraphTicket {
    session: u64,
    generation: u64,
    input_epoch: u64,
    require_fresh: bool,
}

impl GraphTicket {
    /// The same leave, refused once anything changes while the graph is read.
    pub(super) const fn requiring_fresh(self) -> Self {
        Self {
            require_fresh: true,
            ..self
        }
    }
}

impl GraphCache {
    /// The cached graph for `path`, or `None` when nothing has been built yet.
    #[must_use]
    pub fn get(&self, path: &str) -> Option<&GraphSnapshot> {
        self.published(path).map(|published| &published.graph)
    }

    /// Whether a graph has been cached for `path`.
    #[must_use]
    pub fn holds(&self, path: &str) -> bool {
        self.published(path).is_some()
    }

    /// Seed a fixture cache without passing through application publication.
    #[cfg(feature = "test-util")]
    pub fn seed(&mut self, path: &str, snapshot: GraphSnapshot) {
        self.insert(path, snapshot);
    }

    pub(super) fn published(&self, path: &str) -> Option<&PublishedGraph> {
        self.repositories.get(path)?.published.as_ref()
    }

    pub(super) fn session(&self, path: &str) -> Option<u64> {
        self.repositories.get(path).map(|open| open.session)
    }

    pub(super) fn require_session(&self, path: &str, session: u64) -> Result<(), TrunkError> {
        if self.session(path) == Some(session) {
            Ok(())
        } else {
            Err(TrunkError::new(Code::NotOpen, "Repository session closed"))
        }
    }

    /// Refuses a write once another has begun after it.
    pub(super) fn require_latest(&self, path: &str, ticket: GraphTicket) -> Result<(), TrunkError> {
        self.require_session(path, ticket.session)?;
        if self.repositories[path].generation == ticket.generation {
            Ok(())
        } else {
            Err(superseded())
        }
    }

    pub(super) fn open_session(&mut self, path: &str) {
        self.closed.remove(path);
        self.repositories.remove(path);
        self.opening(path);
    }

    pub(super) fn forget(&mut self, path: &str) {
        self.repositories.remove(path);
        self.closed.insert(path.to_owned());
    }

    pub(super) fn capture_session(&mut self, path: &str) -> Result<u64, TrunkError> {
        self.refuse_closed(path)?;
        Ok(self.opening(path).session)
    }

    pub(super) fn begin(&mut self, path: &str) -> Result<GraphTicket, TrunkError> {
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

    /// Records a change on disk, which leaves the published graph unchecked.
    pub(super) fn invalidate(&mut self, path: &str) {
        let Some(open) = self.repositories.get_mut(path) else {
            return;
        };

        self.sequence += 1;
        open.input_epoch = self.sequence;
        if let Some(published) = &mut open.published {
            published.checked = false;
        }
    }

    /// Publishes `snapshot`, captured from `refs` when they held still, unless a newer write
    /// has begun.
    pub(super) fn publish(
        &mut self,
        path: &str,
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

    /// Keeps the graph as it is when the repository would not hold still to be read.
    pub(super) fn retain_current(
        &mut self,
        path: &str,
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

    pub(super) fn insert(&mut self, path: &str, graph: GraphSnapshot) -> &mut PublishedGraph {
        self.sequence += 1;
        let revision = self.sequence;
        let open = self.opening(path);
        open.generation = revision;
        open.published.insert(PublishedGraph {
            graph,
            revision,
            refs: None,
            checked: false,
        })
    }

    fn refuse_closed(&self, path: &str) -> Result<(), TrunkError> {
        if self.closed.contains(path) {
            Err(TrunkError::new(Code::NotOpen, "Repository closed"))
        } else {
            Ok(())
        }
    }

    /// The current opening of `path`, begun here when this is the first anyone asks of it.
    fn opening(&mut self, path: &str) -> &mut RepositoryGraph {
        let sequence = &mut self.sequence;
        self.repositories.entry(path.to_owned()).or_insert_with(|| {
            *sequence += 1;
            RepositoryGraph {
                session: *sequence,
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
