use trunk_review::target::Target;
use trunk_review::test_review::Comment;

use crate::cli::fixtures::output::{parts_missing_from, section_of};
use crate::cli::fixtures::reviewed::Reviewed;

pub(super) fn assert_prints_its_text(target: Target) {
    let repo = Reviewed::new();
    let thread = repo.comment(Comment::saying("what it says").on(target));

    let printed = repo.printed_by(&["thread", thread.as_str()]);

    let section = section_of(&printed);
    let parts = ["**Reviewer:**", "what it says"];
    assert_eq!(parts_missing_from(section, &parts), [""; 0], "{section}");
}
