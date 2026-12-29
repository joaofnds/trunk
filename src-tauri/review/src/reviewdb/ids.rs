use std::fmt;

use rusqlite::Connection;
use rusqlite::types::{FromSql, FromSqlResult, ToSql, ToSqlOutput, ValueRef};
use serde::{Deserialize, Serialize};
use trunk_git::error::TrunkError;
use ts_rs::TS;

use super::statements::Statements;

/// Crockford base32: the digits plus the letters, minus `I`, `L`, `O` and `U`.
/// `I`/`L` read as `1` and `O` as `0`, which is what `normalize` folds; `U` is
/// out so no id spells an English obscenity.
const ALPHABET: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

const ID_LEN: usize = 8;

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

/// Sampled from the OS, not a seeded PRNG: ids are addresses a user types, and a
/// predictable stream would collide across processes.
#[must_use]
fn mint() -> String {
    let mut bytes = [0u8; ID_LEN];
    getrandom::fill(&mut bytes).expect("the OS random source must be available");

    bytes
        .iter()
        .map(|b| char::from(ALPHABET[usize::from(*b) % ALPHABET.len()]))
        .collect()
}

#[must_use]
pub(crate) fn normalize(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(without_lookalikes)
        .collect()
}

const fn without_lookalikes(character: char) -> char {
    match character.to_ascii_uppercase() {
        'I' | 'L' => '1',
        'O' => '0',
        other => other,
    }
}

fn mint_unique_with(
    connection: &Connection,
    table: &'static str,
    mut next: impl FnMut() -> String,
) -> Result<String, TrunkError> {
    let sql = format!("SELECT 1 FROM {table} WHERE id = ?1");

    loop {
        let candidate = next();
        if connection.first(&sql, [&candidate], |_| Ok(()))?.is_none() {
            return Ok(candidate);
        }
    }
}

#[cfg(test)]
mod tests;
