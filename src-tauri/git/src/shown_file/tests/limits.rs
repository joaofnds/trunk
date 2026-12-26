use crate::line_origin::{MAX_LINES, MAX_TEXT_BYTES};
use crate::shown_file::Limits;

pub(super) fn bytes(bytes: u64) -> Limits {
    Limits {
        bytes,
        lines: MAX_LINES,
    }
}

pub(super) fn lines(lines: u32) -> Limits {
    Limits {
        bytes: MAX_TEXT_BYTES,
        lines,
    }
}
