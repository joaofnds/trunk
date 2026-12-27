use super::{Blame, Detection};

pub(super) const PLAIN: Detection = Detection {
    ignore_whitespace: false,
    moves: false,
    copies: false,
};

pub(super) fn authors(blame: &Blame) -> Vec<(u32, u32, &str)> {
    blame
        .runs
        .iter()
        .map(|run| {
            (
                run.line,
                run.count,
                blame.commits[&run.commit].author_name.as_str(),
            )
        })
        .collect()
}
