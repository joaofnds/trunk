use crate::markdown::tests::fixtures::assert_tag_balanced;
use crate::markdown::word_merge::html_token_merge;

#[track_caller]
pub(super) fn merge(before: &str, after: &str) -> String {
    let merged = html_token_merge(before, after).expect("the two versions merge");
    assert_tag_balanced(&merged);

    merged
}

pub(super) fn image(rev: &str, path: &str) -> String {
    format!("<img src=\"trunk-asset://asset/?repo=%2Fr&amp;rev={rev}&amp;path={path}\">")
}
