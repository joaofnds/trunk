use trunk_git::error::{Code, TrunkError};
use trunk_git::graph::CommitMemo;
use trunk_git::graph_input::{GraphSnapshot, GraphSource, RefVisibility};

use crate::ref_state::RefState;

/// Capture after a command's mutation, retrying concurrent input changes.
///
/// # Errors
///
/// Returns repository read errors. A repeatedly superseded capture is returned as
/// changed so publication can preserve the command's outcome without caching it.
pub(crate) fn read_graph(
    repo: &mut git2::Repository,
    memo: &CommitMemo,
) -> Result<GraphRead, TrunkError> {
    read_graph_with_capture(repo, |repo| {
        trunk_git::graph::capture_remembering(repo, memo)
    })
}

pub(super) fn read_graph_with_capture(
    repo: &mut git2::Repository,
    mut capture: impl FnMut(&mut git2::Repository) -> Result<GraphSource, TrunkError>,
) -> Result<GraphRead, TrunkError> {
    const CAPTURE_ATTEMPTS: usize = 3;
    let mut remaining = CAPTURE_ATTEMPTS;
    loop {
        let before = RefState::read(repo)?;
        let source = capture(repo)?;
        let after = RefState::read(repo)?;
        let read = GraphRead::checked(source, before, after);
        remaining -= 1;
        if !read.changed || remaining == 0 {
            return Ok(read);
        }
    }
}

/// A capture and the inexpensive input state it was checked against.
#[derive(Debug)]
pub struct GraphRead {
    pub source: GraphSource,
    pub(super) ref_state: Option<RefState>,
    pub(super) changed: bool,
}

impl GraphRead {
    /// The graph this capture shows, refused when the repository changed while it was read.
    pub(super) fn laid_out(
        self,
        visibility: RefVisibility,
    ) -> Result<(GraphSnapshot, Option<RefState>), TrunkError> {
        if self.changed {
            return Err(TrunkError::new(
                Code::GraphChanged,
                "Repository changed while refreshing its graph",
            ));
        }
        Ok((GraphSnapshot::new(self.source, visibility), self.ref_state))
    }

    pub(super) fn checked(source: GraphSource, before: RefState, after: RefState) -> Self {
        let changed = before != after;
        Self {
            source,
            ref_state: (!changed).then_some(after),
            changed,
        }
    }
}

#[cfg(any(test, feature = "test-util"))]
impl From<GraphSource> for GraphRead {
    fn from(source: GraphSource) -> Self {
        Self {
            source,
            ref_state: None,
            changed: false,
        }
    }
}

impl std::ops::Deref for GraphRead {
    type Target = GraphSource;

    fn deref(&self) -> &Self::Target {
        &self.source
    }
}

#[cfg(test)]
mod tests;
