use crate::graph_input::GraphSource;
use crate::graph_input::drawn_rows::every_row;
use crate::graph_input::hand_walk::{Walk, commit_ids};
use crate::graph_input::visibility::{RefVisibility, apply_visibility};
use crate::graph_layout::GraphResult;

pub(super) fn laid_out_under(visibility: &RefVisibility, source: &GraphSource) -> GraphResult {
    every_row(&apply_visibility(source, visibility))
}

pub(super) fn main_beside_a_remote_topic() -> GraphSource {
    let [topic, tip, root] = commit_ids();

    Walk::default()
        .row(topic, [root])
        .line([tip, root])
        .checked_out(tip, "main")
        .remote_branch(topic, "origin/topic")
        .source()
}
