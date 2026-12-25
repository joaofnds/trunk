use crate::commit_id::CommitId;
use crate::error::TrunkError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub name: String,
    pub email: String,
    /// Seconds since the epoch.
    pub time: i64,
    pub offset_minutes: i32,
}

impl Signature {
    #[must_use]
    pub fn of(signature: &git2::Signature<'_>) -> Self {
        Self {
            name: String::from_utf8_lossy(signature.name_bytes()).into_owned(),
            email: String::from_utf8_lossy(signature.email_bytes()).into_owned(),
            time: signature.when().seconds(),
            offset_minutes: signature.when().offset_minutes(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub oid: CommitId,
    pub summary: String,
    pub body: Option<String>,
    pub message: String,
    pub author: Signature,
    pub committer: Signature,
    pub parents: Vec<CommitId>,
}

impl Commit {
    #[must_use]
    pub fn of(commit: &git2::Commit<'_>) -> Self {
        Self {
            oid: commit.id().into(),
            summary: summary(commit),
            body: body(commit),
            message: String::from_utf8_lossy(commit.message_bytes()).into_owned(),
            author: Signature::of(&commit.author()),
            committer: Signature::of(&commit.committer()),
            parents: commit.parent_ids().map(CommitId::from).collect(),
        }
    }
}

/// # Errors
///
/// Returns the git error when the commit is there and will not read.
pub fn find(
    repo: &git2::Repository,
    oid: git2::Oid,
) -> Result<Option<git2::Commit<'_>>, TrunkError> {
    match repo.find_commit(oid) {
        Ok(commit) => Ok(Some(commit)),
        Err(absent) if absent.code() == git2::ErrorCode::NotFound => Ok(None),
        Err(unreadable) => Err(unreadable.into()),
    }
}

#[must_use]
pub fn summary(commit: &git2::Commit<'_>) -> String {
    commit
        .summary_bytes()
        .map(|summary| String::from_utf8_lossy(summary).into_owned())
        .unwrap_or_default()
}

#[must_use]
pub fn body(commit: &git2::Commit<'_>) -> Option<String> {
    commit
        .body_bytes()
        .map(|body| String::from_utf8_lossy(body).into_owned())
}

#[cfg(test)]
mod tests;
