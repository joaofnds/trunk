//! What the application answers about reviews, as much of it as the tests read.

use serde::Deserialize;
use trunk_lib::syntax::MergedSpan;
use trunk_review::reviewdb::ids::{ReviewId, ThreadId};

#[derive(Debug, Deserialize)]
pub(crate) struct Reviews {
    pub reviews: Vec<Review>,
    pub active: Option<ReviewContents>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Review {
    pub id: ReviewId,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ReviewContents {
    pub review_id: ReviewId,
    pub threads: Vec<Thread>,
    pub commits: Vec<Commit>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Commit {
    pub summary: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Thread {
    pub id: ThreadId,
    pub text: String,
    pub excerpt_spans: Vec<Vec<MergedSpan>>,
    pub replies: Vec<Reply>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Reply {
    pub seen: bool,
}
