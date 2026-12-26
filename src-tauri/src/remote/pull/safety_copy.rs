use tauri::Runtime;
use trunk_git::copy_after_pull::CopyAfterPull;
use trunk_git::error::{Code, TrunkError};
use trunk_git::pull_safety::{MESSAGE, PullSafetyCopy};

use crate::remote::RemoteCommand;

pub(super) enum Guard {
    NothingToSave,
    Saved(PullSafetyCopy),
    Refused(TrunkError),
}

impl Guard {
    /// A copy that cannot be saved leaves the pull to run unguarded, as git alone would
    /// run it.
    pub(super) async fn save<R: Runtime>(command: &RemoteCommand<'_, R>) -> Self {
        let saved = command.in_repository(PullSafetyCopy::save).await;

        match saved {
            Ok(None) => Self::NothingToSave,
            Ok(Some(copy)) => Self::Saved(copy),
            Err(error) => Self::Refused(error),
        }
    }

    pub(super) async fn settle<R: Runtime>(
        self,
        command: &RemoteCommand<'_, R>,
    ) -> Option<CopyAfterPull> {
        let copy = match self {
            Self::NothingToSave => return None,
            Self::Refused(error) => return Some(CopyAfterPull::NotSaved { why: error.message }),
            Self::Saved(copy) => copy,
        };

        let kept = command
            .in_repository(move |repo| Ok(copy.settle(repo)))
            .await
            .unwrap_or(true);

        kept.then(|| CopyAfterPull::Kept {
            name: MESSAGE.to_owned(),
        })
    }
}

/// `pulled` with the copy it left named on it. A pull that finished turns into an error,
/// the only answer whose words reach the user.
pub(super) fn named_on(
    pulled: Result<(), TrunkError>,
    copy: Option<CopyAfterPull>,
) -> Result<(), TrunkError> {
    let Some(copy) = copy else {
        return pulled;
    };

    let finished_code = match copy {
        CopyAfterPull::Kept { .. } => Code::PullKeptCopy,
        CopyAfterPull::NotSaved { .. } => Code::PullWithoutCopy,
    };
    let ended = pulled
        .err()
        .unwrap_or_else(|| TrunkError::new(finished_code, "The pull finished."));

    Err(TrunkError {
        pull_safety_copy: Some(copy),
        ..ended
    })
}
