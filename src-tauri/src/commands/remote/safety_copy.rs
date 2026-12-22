use std::path::PathBuf;

use trunk_git::error::TrunkError;
use trunk_git::pull_safety::{MESSAGE, PullSafetyCopy};

use crate::activity::Activity;

/// What stands between a pull and the user's uncommitted changes while git runs.
pub(super) enum Guard {
    NothingToSave,
    Saved(PullSafetyCopy),
    Refused(TrunkError),
}

/// What the user is told of the guard once the pull has ended.
pub(super) enum Left {
    Nothing,
    Copy,
    NoCopy(TrunkError),
}

impl Guard {
    /// A copy that cannot be saved leaves the pull to run unguarded, as git alone would
    /// run it.
    pub(super) async fn save(activity: &Activity, location: PathBuf) -> Self {
        let saved = activity
            .spawn_blocking(move || {
                let mut repo = git2::Repository::open(location)?;
                PullSafetyCopy::save(&mut repo)
            })
            .await
            .map_err(|error| TrunkError::new("spawn_error", error.to_string()))
            .flatten();

        match saved {
            Ok(None) => Self::NothingToSave,
            Ok(Some(copy)) => Self::Saved(copy),
            Err(error) => Self::Refused(error),
        }
    }

    /// A copy that cannot be settled stays in the stash list, and is reported as kept.
    pub(super) async fn settle(self, activity: &Activity, location: PathBuf) -> Left {
        let copy = match self {
            Self::NothingToSave => return Left::Nothing,
            Self::Refused(error) => return Left::NoCopy(error),
            Self::Saved(copy) => copy,
        };

        let kept = activity
            .spawn_blocking(move || {
                git2::Repository::open(location).map_or(true, |mut repo| copy.settle(&mut repo))
            })
            .await
            .unwrap_or(true);
        if kept { Left::Copy } else { Left::Nothing }
    }
}

impl Left {
    /// `pulled` with what the guard left named on it. A pull that finished turns into an
    /// error, the only answer whose words reach the user.
    pub(super) fn named_on(self, pulled: Result<(), TrunkError>) -> Result<(), TrunkError> {
        match self {
            Self::Nothing => pulled,
            Self::Copy => Err(stopped_or(pulled, "pull_kept_copy").with_pull_safety_copy(MESSAGE)),
            Self::NoCopy(refused) => Err(stopped_or(pulled, "pull_without_copy")
                .with_pull_safety_copy_refused(refused.message)),
        }
    }
}

/// The error that stopped the pull, or one with `finished_code` when nothing did.
fn stopped_or(pulled: Result<(), TrunkError>, finished_code: &str) -> TrunkError {
    pulled
        .err()
        .unwrap_or_else(|| TrunkError::new(finished_code, "The pull finished."))
}
