use crate::rails::{Link, Marker, Node};

pub(super) fn commit(column: usize, parents: &[usize]) -> Node {
    Node {
        column,
        color: column,
        marker: Marker::Commit,
        links: parents
            .iter()
            .map(|&parent_row| Link {
                parent_row,
                color: column,
                dashed: false,
            })
            .collect(),
    }
}
