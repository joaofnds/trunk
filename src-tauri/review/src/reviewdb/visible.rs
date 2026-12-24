//! What the agent may reach by an id it typed: the threads and reviews that were sent to
//! it and that the user has not put away.
//!
//! An id matches exactly, or as a prefix of one candidate. Anything else, whether missing,
//! unsent, archived or another repo's, answers with one identical `not_found`, and
//! ambiguity is judged among the visible ones alone, so a hidden review's existence never
//! leaks, not even through a prefix collision.
//!
//! A verb that writes asks inside its write, or a review archived in between would still
//! take it.

use super::ids;
use super::reviews::{self, Review};
use super::threads::{self, Thread};
use crate::channel::Channel;
use rusqlite::Connection;
use std::path::Path;
use trunk_git::error::{Code, TrunkError};

/// The thread `raw` names among those the agent was sent in this repo.
///
/// # Errors
///
/// Returns `not_found` when no visible thread matches, `ambiguous_id` when several do,
/// and the `SQLite` error when a query fails.
pub fn thread(conn: &Connection, canonical: &Path, raw: &str) -> Result<Thread, TrunkError> {
    let mut candidates = Vec::new();
    for review in visible_reviews(conn, canonical)? {
        candidates.extend(threads::list_for_review(conn, &review.id, Channel::Agent)?);
    }

    Candidates {
        noun: "thread",
        all: candidates,
        id_of: |thread: &Thread| thread.id.as_str(),
    }
    .named(raw)
}

/// The review `raw` names among those the agent may read in this repo.
///
/// # Errors
///
/// As [`thread`].
pub fn review(conn: &Connection, canonical: &Path, raw: &str) -> Result<Review, TrunkError> {
    Candidates {
        noun: "review",
        all: visible_reviews(conn, canonical)?,
        id_of: |review: &Review| review.id.as_str(),
    }
    .named(raw)
}

fn visible_reviews(conn: &Connection, canonical: &Path) -> Result<Vec<Review>, TrunkError> {
    let mut reviews = reviews::list(conn, canonical)?;
    reviews.retain(|review| review.visible_to_agent);

    Ok(reviews)
}

struct Candidates<T, IdOf: Fn(&T) -> &str> {
    noun: &'static str,
    all: Vec<T>,
    id_of: IdOf,
}

impl<T, IdOf: Fn(&T) -> &str> Candidates<T, IdOf> {
    /// The one candidate whose id `raw` is, or is the start of.
    fn named(self, raw: &str) -> Result<T, TrunkError> {
        let Self { noun, all, id_of } = self;
        let needle = ids::normalize(raw);

        let mut matches: Vec<T> = all
            .into_iter()
            .filter(|c| !needle.is_empty() && id_of(c).starts_with(&needle))
            .collect();
        if let Some(exact) = matches.iter().position(|c| id_of(c) == needle) {
            return Ok(matches.swap_remove(exact));
        }

        match matches.len() {
            1 => Ok(matches.pop().expect("len checked")),
            0 => Err(TrunkError::new(
                Code::NotFound,
                format!("no {noun} with id {raw}"),
            )),
            _ => Err(TrunkError::new(
                Code::AmbiguousId,
                format!(
                    "id `{raw}` matches {}",
                    matches
                        .iter()
                        .map(|c| id_of(c).to_string())
                        .collect::<Vec<_>>()
                        .join(" and ")
                ),
            )),
        }
    }
}

#[cfg(test)]
mod tests;
