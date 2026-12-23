//! The word each of the review's closed sets is stored as, both ways.

use rusqlite::ToSql;
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, ValueRef};

use super::anchor::Kind;
use crate::anchor::{Side, Source};
use crate::channel::Channel;
use crate::thread_state::ThreadState;

macro_rules! stored_as_word {
    ($set:ident { $($member:ident => $word:literal),+ $(,)? }) => {
        impl ToSql for $set {
            fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
                Ok(match self {
                    $(Self::$member => $word.into(),)+
                })
            }
        }

        /// A word this build does not know fails the read. Defaulting would render a real
        /// comment as something it is not, with nothing anomalous on screen.
        impl FromSql for $set {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                match value.as_str()? {
                    $($word => Ok(Self::$member),)+
                    unknown => Err(FromSqlError::Other(
                        format!("unknown {} {unknown:?}", stringify!($set)).into(),
                    )),
                }
            }
        }
    };
}

stored_as_word!(ThreadState {
    Open => "open",
    Addressed => "addressed",
    Done => "done",
    Dismissed => "dismissed",
});

stored_as_word!(Channel {
    Human => "human",
    Agent => "agent",
});

stored_as_word!(Source {
    Diff => "Diff",
    FullFile => "FullFile",
});

stored_as_word!(Side {
    Old => "Old",
    New => "New",
});

stored_as_word!(Kind {
    Diff => "diff",
    Commit => "commit",
    CurrentFile => "current_file",
    None => "none",
});

#[cfg(test)]
mod tests;
