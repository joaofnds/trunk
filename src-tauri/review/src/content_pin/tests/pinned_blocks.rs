use crate::content_pin::ContentPin;
use crate::test_review::run_of;

pub(super) fn file(lines: &[&str]) -> String {
    lines.join("\n")
}

pub(super) fn pinned(block: &str, ordinal: u32) -> ContentPin {
    ContentPin {
        file_path: "a.txt".to_owned(),
        block: block.to_owned(),
        ordinal,
        span: run_of(1..=1).into(),
    }
}
