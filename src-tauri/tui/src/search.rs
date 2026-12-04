//! Finding a commit in the graph by its message, its author or its SHA, as Trunk's
//! `search_commits_inner` matches those.
//!
//! Trunk also matches the names of a commit's refs, which the sidebar here lists, each
//! selecting its commit.
//!
//! See `src-tauri/src/commands/history.rs` in the trunk repository at 259699f.

use std::fmt;

use trunk_git::types::GraphCommit;

/// What a search looks for: its query as typed, and in lower case, as it matches
/// without regard to case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    query: String,
    lowered: String,
}

impl Pattern {
    /// The pattern `query` asks for, without the spaces around it, or none when it is
    /// blank.
    #[must_use]
    pub fn new(query: &str) -> Option<Self> {
        let query = query.trim();

        (!query.is_empty()).then(|| Self {
            query: query.to_owned(),
            lowered: query.to_lowercase(),
        })
    }

    /// Whether `commit`'s SHA starts with the pattern, or its message or its author's
    /// name holds it.
    #[must_use]
    pub fn finds(&self, commit: &GraphCommit) -> bool {
        let holds = |text: &str| text.to_lowercase().contains(&self.lowered);

        commit.oid.starts_with(&self.lowered)
            || holds(&commit.summary)
            || commit.body.as_deref().is_some_and(holds)
            || holds(&commit.author_name)
    }
}

/// The query as typed.
impl fmt::Display for Pattern {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.query)
    }
}

#[cfg(test)]
mod tests {
    use trunk_git::types::GraphCommit;

    use super::Pattern;
    use crate::fixture::graph_commit;

    #[test]
    fn a_pattern_finds_a_commit_whose_summary_holds_it_whatever_the_case() {
        let pattern = Pattern::new("Search").unwrap();

        assert!(pattern.finds(&graph_commit("c", "feat: add SEARCH")));
    }

    #[test]
    fn a_blank_query_makes_no_pattern() {
        assert_eq!(Pattern::new(" \t "), None);
    }

    #[test]
    fn a_pattern_leaves_out_the_spaces_around_its_query() {
        let pattern = Pattern::new("  fix ").unwrap();

        assert!(pattern.finds(&graph_commit("c", "fix: the footer")));
    }

    macro_rules! finds_cases {
        ($($name:ident: $query:expr, $commit:expr => $expected:expr,)*) => {$(
            #[test]
            fn $name() {
                let pattern = Pattern::new($query).unwrap();

                assert_eq!(pattern.finds(&$commit), $expected);
            }
        )*};
    }

    finds_cases! {
        a_pattern_finds_a_commit_whose_body_holds_it: "flaky",
            GraphCommit { body: Some("The test was Flaky.\n".to_owned()), ..graph_commit("c", "fix") }
            => true,
        a_pattern_finds_a_commit_whose_author_holds_it: "grace",
            GraphCommit { author_name: "Grace Hopper".to_owned(), ..graph_commit("c", "fix") }
            => true,
        a_pattern_finds_a_commit_whose_sha_starts_with_it: "9F3A",
            graph_commit("9f3a0c1", "fix") => true,
        a_pattern_misses_a_commit_whose_sha_holds_it_further_in: "3a0c",
            graph_commit("9f3a0c1", "fix") => false,
        a_pattern_misses_a_commit_that_holds_it_nowhere: "search",
            GraphCommit { body: Some("body\n".to_owned()), ..graph_commit("c", "fix") }
            => false,
    }
}
