use trunk_git::graph_layout::GraphCommit;
use trunk_git::refs::Refs;

#[derive(Default)]
pub struct History {
    pub refs: Refs,
    pub commits: Vec<GraphCommit>,
    pub worktree_dirty: bool,
}
