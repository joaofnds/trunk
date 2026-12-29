use trunk_git::error::{Code, TrunkError};
use trunk_git::graph::CommitMemo;
use trunk_git::graph_input::{GraphSnapshot, GraphSource, RefVisibility};

use crate::ref_state::RefState;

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
        let read = GraphRead::checked(source, &before, after);
        remaining -= 1;
        if read.ref_state.is_some() || remaining == 0 {
            return Ok(read);
        }
    }
}

#[derive(Debug)]
pub struct GraphRead {
    pub source: GraphSource,
    /// `None` when the refs moved while the graph was captured.
    pub(super) ref_state: Option<RefState>,
}

impl GraphRead {
    pub(super) fn laid_out(
        self,
        visibility: RefVisibility,
    ) -> Result<(GraphSnapshot, RefState), TrunkError> {
        let ref_state = self.ref_state.ok_or_else(|| {
            TrunkError::new(
                Code::GraphChanged,
                "Repository changed while refreshing its graph",
            )
        })?;

        Ok((GraphSnapshot::new(self.source, visibility), ref_state))
    }

    pub(super) fn checked(source: GraphSource, before: &RefState, after: RefState) -> Self {
        Self {
            source,
            ref_state: (*before == after).then_some(after),
        }
    }
}

#[cfg(test)]
mod tests;
