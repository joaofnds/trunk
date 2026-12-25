//! Finding a commit by what a reader remembers of it: the start of its SHA, words of its
//! message, the name of a ref on it, or its author's name, whatever their case.

use std::fmt;
use ts_rs::TS;

use serde::Serialize;

use crate::commit_id::CommitId;
use crate::graph_input::GraphSnapshot;
use crate::types::{GraphCommit, RefLabel};

/// The part of a commit a query matched.
#[derive(Debug, Serialize, Clone, PartialEq, Eq, TS)]
pub enum MatchType {
    Sha,
    Message,
    Ref,
    Author,
}

/// A commit a query matched, with every part of it that matched.
#[derive(Debug, Serialize, Clone, TS)]
pub struct SearchResult {
    pub oid: CommitId,
    pub match_types: Vec<MatchType>,
}

/// The parts of a commit a query is matched against.
#[derive(Debug, Clone, Copy)]
pub struct CommitText<'a> {
    pub oid: CommitId,
    pub summary: &'a str,
    pub body: Option<&'a str>,
    pub author_name: &'a str,
    pub refs: &'a [RefLabel],
}

impl<'a> From<&'a GraphCommit> for CommitText<'a> {
    fn from(row: &'a GraphCommit) -> Self {
        Self {
            oid: row.oid,
            summary: &row.summary,
            body: row.body.as_deref(),
            author_name: &row.author_name,
            refs: &row.refs,
        }
    }
}

/// What a reader searches the history for, as they typed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    typed: String,
    lowered: String,
}

impl Query {
    /// The query `typed` asks for, without the spaces around it, or none when it is
    /// blank.
    #[must_use]
    pub fn new(typed: &str) -> Option<Self> {
        let typed = typed.trim();

        (!typed.is_empty()).then(|| Self {
            typed: typed.to_owned(),
            lowered: typed.to_lowercase(),
        })
    }

    /// Every part of `commit` the query matches: a SHA that starts with it, then a
    /// message, a ref's short name or an author's name that holds it.
    #[must_use]
    pub fn matches(&self, commit: &CommitText<'_>) -> Vec<MatchType> {
        let holds = |text: &str| text.to_lowercase().contains(&self.lowered);
        let parts = [
            (
                MatchType::Sha,
                commit.oid.to_string().starts_with(&self.lowered),
            ),
            (
                MatchType::Message,
                holds(commit.summary) || commit.body.is_some_and(holds),
            ),
            (
                MatchType::Ref,
                commit.refs.iter().any(|label| holds(&label.short_name)),
            ),
            (MatchType::Author, holds(commit.author_name)),
        ];

        parts
            .into_iter()
            .filter_map(|(part, matched)| matched.then_some(part))
            .collect()
    }
}

/// The query as the reader typed it.
impl fmt::Display for Query {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.typed)
    }
}

/// The commits `graph` shows that match what a reader typed, in the graph's order. A blank
/// query matches none.
#[must_use]
pub fn search(graph: &GraphSnapshot, typed: &str) -> Vec<SearchResult> {
    let Some(query) = Query::new(typed) else {
        return Vec::new();
    };

    graph
        .commits()
        .filter_map(|(oid, facts, refs)| {
            let oid = CommitId::from(oid);
            let match_types = query.matches(&CommitText {
                oid,
                summary: &facts.summary,
                body: facts.body.as_deref(),
                author_name: &facts.author_name,
                refs,
            });

            (!match_types.is_empty()).then_some(SearchResult { oid, match_types })
        })
        .collect()
}

#[cfg(test)]
mod tests;
