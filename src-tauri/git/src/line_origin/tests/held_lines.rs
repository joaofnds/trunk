use crate::line_origin::LineOrigin;
use crate::test_versions::{HEAD, MERGE_HEAD, start_at};

pub(super) fn held_by_head(line: u32) -> LineOrigin {
    LineOrigin::Held {
        start: start_at(HEAD),
        line,
    }
}

pub(super) fn held_by_merge_head(line: u32) -> LineOrigin {
    LineOrigin::Held {
        start: start_at(MERGE_HEAD),
        line,
    }
}
