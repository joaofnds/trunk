use trunk_git::test_repo::{TestRepository, conflict};
use trunk_git::widen;

use super::PATH;
use crate::syntax::MergedSpan;

pub(super) fn conflicted_over_a_shortcut() -> TestRepository {
    let repository = TestRepository::new_empty();
    conflict(
        &repository.repo(),
        PATH,
        [
            "const shortcut = 'Ctrl+A';",
            "const shortcut = 'Ctrl+F';",
            "const shortcut = 'Ctrl+K';",
        ],
    );

    repository
}

pub(super) fn text_of(
    spans: &[MergedSpan],
    line: &str,
    keep: impl Fn(&&MergedSpan) -> bool,
) -> String {
    let units: Vec<u16> = line.encode_utf16().collect();

    spans
        .iter()
        .filter(keep)
        .map(|span| String::from_utf16(&units[widen::indexes(span.start..span.end)]).unwrap())
        .collect()
}
