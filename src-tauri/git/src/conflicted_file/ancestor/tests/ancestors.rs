use crate::conflicted_file::ancestor::{ShownConflict, marked_ancestor};

pub(super) fn first_ancestor<'a>(working: &'a str, ancestor: &str) -> Option<Vec<&'a str>> {
    let shown = ShownConflict {
        ordinal: 0,
        ours: &["mine".to_owned()],
        theirs: &["yours".to_owned()],
    };

    marked_ancestor(working, 7, shown, ancestor)
}
