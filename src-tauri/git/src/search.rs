use std::fmt;
use ts_rs::TS;

use serde::Serialize;

use crate::commit_id::CommitId;
use crate::graph_input::GraphSnapshot;
use crate::graph_layout::{GraphCommit, RefLabel};

#[derive(Debug, Serialize, Clone, PartialEq, Eq, TS)]
pub enum MatchType {
    Sha,
    Message,
    Ref,
    Author,
}

#[derive(Debug, Serialize, Clone, TS)]
pub struct SearchResult {
    pub oid: CommitId,
    pub match_types: Vec<MatchType>,
}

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    typed: String,
    lowered: String,
}

impl Query {
    #[must_use]
    pub fn new(typed: &str) -> Option<Self> {
        let typed = typed.trim();

        (!typed.is_empty()).then(|| Self {
            typed: typed.to_owned(),
            lowered: typed.to_lowercase(),
        })
    }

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

impl fmt::Display for Query {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.typed)
    }
}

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
