use crate::commit_id::CommitId;
use crate::error::{Code, TrunkError};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Which version of a file to read.
///
/// Shared by the block-diff renderer and the `trunk-asset://` protocol handler so
/// both agree on what "the file at this rev" means. The frontend derives it
/// from `diffKind` + side.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum RevSpec {
    WorkingTree,
    Index,
    Head,
    /// The file does not exist at this rev — e.g. the before side of a root
    /// commit (no parent tree). Every read maps to `not_found`, so the diff
    /// renders the present side alone.
    Empty,
    Commit {
        oid: CommitId,
    },
}

impl RevSpec {
    /// Encode as the *host* of a `trunk-asset://<token>/<path>` URL. Kept
    /// colon-free (`commit-<oid>`, not `commit:<oid>`) so it is a valid URI
    /// authority — a colon there reads as `host:port` and the URL parser (and
    /// ammonia) reject it. The keywords can't collide with a hex oid, so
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

    /// The rev a `trunk-asset://` URL token names.
    ///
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
