use super::inputs::fixture;
use crate::graph_input::{FixtureInput, layout};
use crate::graph_layout::GraphResult;
use crate::layout_dump;

pub(super) fn walk(input: &FixtureInput, offset: usize, limit: usize) -> GraphResult {
    layout(&input.capture.to_source(), offset, limit)
}

pub(super) fn layout_of(name: &str) -> String {
    layout_dump::render(&walk(&fixture(name), 0, usize::MAX))
}
