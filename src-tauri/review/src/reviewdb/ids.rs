//! The ids of reviews, threads and replies: 8-char random Crockford base32,
//! uppercase-canonical, resolved by unambiguous prefix.

use super::statements::Statements;
use rusqlite::Connection;
use rusqlite::types::{FromSql, FromSqlResult, ToSql, ToSqlOutput, ValueRef};
use serde::{Deserialize, Serialize};
use std::fmt;
use trunk_git::error::TrunkError;
use ts_rs::TS;

/// Crockford base32: the digits plus the letters, minus `I`, `L`, `O` and `U`.
/// `I`/`L` read as `1` and `O` as `0`, which is what `normalize` folds; `U` is
/// out so no id spells an English obscenity.
const ALPHABET: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

const ID_LEN: usize = 8;

/// An id type of its own per table, so a thread's id cannot stand in for its review's.
macro_rules! id {
    ($name:ident, $table:literal) => {
        #[derive(
            Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS,
        )]
        #[ts(type = "string")]
        pub struct $name(String);

        impl $name {
            pub(crate) fn mint(conn: &Connection) -> Result<Self, TrunkError> {
                mint_unique_with(conn, $table, mint).map(Self)
            }

            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl From<&str> for $name {
            fn from(written: &str) -> Self {
                Self(written.to_owned())
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }

        impl ToSql for $name {
            fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
                self.0.to_sql()
            }
        }

        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                String::column_result(value).map(Self)
            }
        }
    };
}

id!(ReviewId, "reviews");
id!(ThreadId, "threads");
id!(ReplyId, "replies");

/// A fresh random id.
///
/// Sampled from the OS, not a seeded PRNG: ids are addresses a user types, and a
/// predictable stream would collide across processes.
///
/// # Panics
///
/// Panics when the operating system's random source is unavailable.
#[must_use]
fn mint() -> String {
    let mut bytes = [0u8; ID_LEN];
    getrandom::fill(&mut bytes).expect("the OS random source must be available");

    bytes
        .iter()
        .map(|b| ALPHABET[(*b as usize) % ALPHABET.len()] as char)
        .collect()
}

/// Fold a typed or pasted id to its canonical form: uppercase, with the glyphs
/// Crockford treats as confusable mapped onto the digits they resemble.
#[must_use]
pub(crate) fn normalize(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| match c.to_ascii_uppercase() {
            'I' | 'L' => '1',
            'O' => '0',
            other => other,
        })
        .collect()
}

/// Take candidates from `next` until one is free in `table`, so a test can force the
/// conflict a random source reaches once in 32^8 tries.
///
/// # Errors
///
/// Returns the `SQLite` error when the query fails.
fn mint_unique_with(
    conn: &Connection,
    table: &'static str,
    mut next: impl FnMut() -> String,
) -> Result<String, TrunkError> {
    let sql = format!("SELECT 1 FROM {table} WHERE id = ?1");

    loop {
        let candidate = next();
        if conn.first(&sql, [&candidate], |_| Ok(()))?.is_none() {
            return Ok(candidate);
        }
    }
}

#[cfg(test)]
mod tests;
