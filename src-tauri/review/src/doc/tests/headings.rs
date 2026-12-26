use super::fixtures::review;
use crate::doc::{DocThread, render};

pub(super) fn headings(document: &str) -> Vec<&str> {
    document
        .lines()
        .filter(|line| line.starts_with('#'))
        .collect()
}

#[track_caller]
pub(super) fn assert_headings_under_anchored(threads: Vec<DocThread>, expected: &[&str]) {
    let document = render(&review(threads));

    let (_, anchored) = document
        .split_once("## Anchored Comments")
        .expect("the document has comments on code");
    assert_eq!(headings(anchored), expected);
}
