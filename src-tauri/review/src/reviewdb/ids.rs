//! Short ids: 8-char random Crockford base32, uppercase-canonical, resolved by
//! unambiguous prefix (D12). One scheme for reviews and threads.

use super::statements::Statements;
use rusqlite::Connection;
use trunk_git::error::TrunkError;

/// Crockford base32: the digits plus the letters, minus `I`, `L`, `O` and `U`.
/// `I`/`L` read as `1` and `O` as `0`, which is what `normalize` folds; `U` is
/// out so no id spells an English obscenity.
const ALPHABET: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

const ID_LEN: usize = 8;

/// Which table an id is minted for. One id scheme, three populations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IdKind {
    Review,
    Thread,
    Reply,
}

impl IdKind {
    const fn table(self) -> &'static str {
        match self {
            Self::Review => "reviews",
            Self::Thread => "threads",
            Self::Reply => "replies",
        }
    }
}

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

/// Mint an id that is free in `kind`'s table, regenerating on conflict.
///
/// # Errors
///
/// Returns the `SQLite` error when the query fails.
pub(crate) fn mint_unique(conn: &Connection, kind: IdKind) -> Result<String, TrunkError> {
    mint_unique_with(conn, kind, mint)
}

/// The seam `mint_unique` is built on: `next` supplies candidates so a test can
/// force the conflict a random source reaches once in 32^8 tries.
///
/// # Errors
///
/// Returns the `SQLite` error when the query fails.
fn mint_unique_with(
    conn: &Connection,
    kind: IdKind,
    mut next: impl FnMut() -> String,
) -> Result<String, TrunkError> {
    let sql = format!("SELECT 1 FROM {} WHERE id = ?1", kind.table());

    loop {
        let candidate = next();
        if conn.first(&sql, [&candidate], |_| Ok(()))?.is_none() {
            return Ok(candidate);
        }
    }
}

#[cfg(test)]
mod tests;
