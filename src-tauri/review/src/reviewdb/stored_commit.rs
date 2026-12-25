//! How the store holds a commit id, which is its whole text.

use rusqlite::ToSql;
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, ValueRef};
use trunk_git::commit_id::CommitId;

pub(super) struct StoredCommit(pub(super) CommitId);

impl StoredCommit {
    pub(super) const fn id(self) -> CommitId {
        self.0
    }
}

impl ToSql for StoredCommit {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(self.0.to_string().into())
    }
}

impl FromSql for StoredCommit {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        value
            .as_str()?
            .parse()
            .map(Self)
            .map_err(FromSqlError::other)
    }
}
