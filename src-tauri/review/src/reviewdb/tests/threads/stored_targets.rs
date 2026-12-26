use crate::target::Target;
use crate::test_review::{Comment, ReviewRepo};

pub(super) fn stored(target: Target) -> Target {
    let repo = ReviewRepo::empty();
    repo.submit(Comment::saying("why?").on(target), 1_000);

    repo.only_thread().target
}
