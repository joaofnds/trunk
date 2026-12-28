use crate::markdown::tests::fixtures::assert_tag_balanced;
use crate::markdown::word_merge::html_token_merge;

#[track_caller]
pub(super) fn merge(before: &str, after: &str) -> String {
    let merged = html_token_merge(before, after).expect("the two versions merge");
    assert_tag_balanced(&merged);

    merged
}
