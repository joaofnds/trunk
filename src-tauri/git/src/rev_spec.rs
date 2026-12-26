use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum RevSpec {
    WorkingTree,
    Index,
    Head,
    /// The file does not exist at this rev, as on the before side of a root
    /// commit. Every read maps to `not_found`, so the diff renders the present
    /// side alone.
    Empty,
    Commit {
        oid: CommitId,
    },
}

impl RevSpec {
    /// Encode as the *host* of a `trunk-asset://<token>/<path>` URL. Kept
    /// colon-free (`commit-<oid>`, not `commit:<oid>`) so it is a valid URI
    /// authority, since a colon there reads as `host:port` and the URL parser
    /// (and ammonia) reject it. The keywords can't collide with a hex oid, so
    /// decoding stays unambiguous.
    #[must_use]
    pub fn to_url_token(&self) -> String {
        match self {
            Self::WorkingTree => "working-tree".to_string(),
            Self::Index => "index".to_string(),
            Self::Head => "head".to_string(),
            Self::Empty => "empty".to_string(),
            Self::Commit { oid } => format!("commit-{oid}"),
        }
    }

    /// # Errors
    ///
    /// Returns `invalid_rev` when the token is not one of the fixed names and
    /// is not a `commit-<oid>` form, and `invalid_oid` when that form holds no
    /// whole commit id.
    pub fn from_url_token(token: &str) -> Result<Self, TrunkError> {
        match token {
            "working-tree" => Ok(Self::WorkingTree),
            "index" => Ok(Self::Index),
            "head" => Ok(Self::Head),
            "empty" => Ok(Self::Empty),
            other => match other.strip_prefix("commit-") {
                Some(oid) => Ok(Self::Commit { oid: oid.parse()? }),
                None => Err(TrunkError::new(
                    Code::InvalidRev,
                    format!("unknown rev token: {other}"),
                )),
            },
        }
    }
}

#[cfg(test)]
mod tests;
