//! Short ids: 8-char random Crockford base32, uppercase-canonical, resolved by
//! unambiguous prefix (D12). One scheme for reviews and threads.

use super::{Store, sqlite_error};
use rusqlite::Connection;
use trunk_git::error::{Code, TrunkError};

/// Crockford base32: the digits plus the letters, minus `I`, `L`, `O` and `U`.
/// `I`/`L` read as `1` and `O` as `0`, which is what `normalize` folds; `U` is
/// out so no id spells an English obscenity.
const ALPHABET: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

pub const ID_LEN: usize = 8;

/// Which table a prefix is resolved against. One id scheme, three populations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdKind {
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

#[derive(Debug, PartialEq, Eq)]
pub enum ResolveError {
    NotFound,
    Ambiguous(Vec<String>),
    Store(TrunkError),
}

impl From<ResolveError> for TrunkError {
    fn from(e: ResolveError) -> Self {
        match e {
            ResolveError::NotFound => Self::new(Code::NotFound, "No such id"),
            ResolveError::Ambiguous(matches) => Self::new(
                Code::AmbiguousId,
                format!(
                    "Prefix matches {} ids: {}",
                    matches.len(),
                    matches.join(", ")
                ),
            ),
            ResolveError::Store(e) => e,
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
pub fn mint() -> String {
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
pub fn normalize(raw: &str) -> String {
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
pub fn mint_unique(conn: &Connection, kind: IdKind) -> Result<String, TrunkError> {
    mint_unique_with(conn, kind, mint)
}

/// The seam `mint_unique` is built on: `next` supplies candidates so a test can
/// force the conflict a random source reaches once in 32^8 tries.
///
/// # Errors
///
/// Returns the `SQLite` error when the query fails.
pub fn mint_unique_with(
    conn: &Connection,
    kind: IdKind,
    mut next: impl FnMut() -> String,
) -> Result<String, TrunkError> {
    let sql = format!("SELECT 1 FROM {} WHERE id = ?1", kind.table());

    loop {
        let candidate = next();
        let taken = conn
            .query_row(&sql, [&candidate], |_| Ok(()))
            .optional_row()?;
        if !taken {
            return Ok(candidate);
        }
    }
}

/// git-style prefix addressing: an exact id wins outright, otherwise the prefix
/// must match exactly one row.
///
/// # Errors
///
/// Returns `NotFound` when nothing matches or `raw` holds a character a
/// minted id cannot, `Ambiguous` with the candidates when the prefix matches
/// more than one, and `Store` when the query fails.
///
/// # Panics
///
/// Panics when the store's lock is poisoned.
pub fn resolve_prefix(store: &Store, kind: IdKind, raw: &str) -> Result<String, ResolveError> {
    let needle = normalize(raw);
    // The needle reaches `LIKE ?1 || '%'`, where `%` and `_` are wildcards. A
    // minted id can only hold alphabet characters, so refusing everything else
    // removes the wildcard class rather than escaping it.
    if needle.is_empty() || !needle.bytes().all(|b| ALPHABET.contains(&b)) {
        return Err(ResolveError::NotFound);
    }

    let matches = store
        .read(|conn| {
            let mut stmt = conn
                .prepare(&format!(
                    "SELECT id FROM {} WHERE id LIKE ?1 || '%' ORDER BY id",
                    kind.table()
                ))
                .map_err(sqlite_error)?;
            let rows = stmt
                .query_map([&needle], |row| row.get::<_, String>(0))
                .map_err(sqlite_error)?
                .collect::<Result<Vec<String>, _>>()
                .map_err(sqlite_error)?;
            Ok(rows)
        })
        .map_err(ResolveError::Store)?;

    match matches.len() {
        0 => Err(ResolveError::NotFound),
        1 => Ok(matches.into_iter().next().unwrap()),
        _ => Err(ResolveError::Ambiguous(matches)),
    }
}

/// `query_row` returns `QueryReturnedNoRows` for a miss; this reads that as
/// "absent" and leaves every other failure an error.
trait OptionalRow {
    fn optional_row(self) -> Result<bool, TrunkError>;
}

impl OptionalRow for Result<(), rusqlite::Error> {
    fn optional_row(self) -> Result<bool, TrunkError> {
        match self {
            Ok(()) => Ok(true),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(false),
            Err(e) => Err(sqlite_error(e)),
        }
    }
}

#[cfg(test)]
mod tests;
