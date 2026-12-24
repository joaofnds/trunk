//! Running one statement against the store, with a driver failure already translated.

use std::collections::HashMap;
use std::hash::Hash;

use rusqlite::{Connection, OptionalExtension, Params, Row};
use trunk_git::error::TrunkError;

use super::sqlite_error;

/// The ways the store runs a statement. A row reader answers in the driver's own error,
/// so it reads its columns with `?`, and the failure is translated here once.
///
/// # Errors
///
/// Each returns the `SQLite` error when the statement fails or a row will not read.
pub(crate) trait Statements {
    /// Run a statement that returns no rows, and say how many it changed.
    fn run(&self, sql: &str, params: impl Params) -> Result<usize, TrunkError>;

    /// The one row a statement always has, such as a count.
    fn one<T>(
        &self,
        sql: &str,
        params: impl Params,
        read: impl FnOnce(&Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<T, TrunkError>;

    /// The first row, or `None` when there is none.
    fn first<T>(
        &self,
        sql: &str,
        params: impl Params,
        read: impl FnOnce(&Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Option<T>, TrunkError>;

    /// Every row, in the order the statement gives them.
    fn all<T>(
        &self,
        sql: &str,
        params: impl Params,
        read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Vec<T>, TrunkError>;
}

impl Statements for Connection {
    fn run(&self, sql: &str, params: impl Params) -> Result<usize, TrunkError> {
        self.execute(sql, params).map_err(sqlite_error)
    }

    fn one<T>(
        &self,
        sql: &str,
        params: impl Params,
        read: impl FnOnce(&Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<T, TrunkError> {
        self.query_row(sql, params, read).map_err(sqlite_error)
    }

    fn first<T>(
        &self,
        sql: &str,
        params: impl Params,
        read: impl FnOnce(&Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Option<T>, TrunkError> {
        self.query_row(sql, params, read)
            .optional()
            .map_err(sqlite_error)
    }

    fn all<T>(
        &self,
        sql: &str,
        params: impl Params,
        read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
    ) -> Result<Vec<T>, TrunkError> {
        let mut statement = self.prepare(sql).map_err(sqlite_error)?;
        let rows = statement.query_map(params, read).map_err(sqlite_error)?;

        rows.collect::<Result<_, _>>().map_err(sqlite_error)
    }
}

/// The `?, ?, ?` an `IN` list of `count` values takes.
pub(crate) fn placeholders(count: usize) -> String {
    vec!["?"; count].join(",")
}

/// Rows read with the id each belongs to, gathered by it in the order they came.
pub(crate) fn by_id<Id: Eq + Hash, T>(rows: Vec<(Id, T)>) -> HashMap<Id, Vec<T>> {
    let mut gathered: HashMap<Id, Vec<T>> = HashMap::new();
    for (id, row) in rows {
        gathered.entry(id).or_default().push(row);
    }

    gathered
}
