use crate::graph_input::hand_walk::{Walk, commit_ids};

pub(super) fn branch_behind_its_upstream() -> Walk {
    let [upstream, tip, root] = commit_ids();

    Walk::default()
        .line([upstream, tip, root])
        .head(tip)
        .upstream(upstream)
}
