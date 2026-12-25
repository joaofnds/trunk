use tauri::Runtime;
use trunk_git::error::{Code, TrunkError};
use trunk_git::pull_safety::{MESSAGE, PullSafetyCopy};

use crate::remote::RemoteCommand;

pub(super) enum Guard {
    NothingToSave,
    Saved(PullSafetyCopy),
    Refused(TrunkError),
}

pub(super) enum Left {
    Nothing,
    Copy,
    NoCopy(TrunkError),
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

    pub(super) async fn settle<R: Runtime>(self, command: &RemoteCommand<'_, R>) -> Left {
        let copy = match self {
            Self::NothingToSave => return Left::Nothing,
            Self::Refused(error) => return Left::NoCopy(error),
            Self::Saved(copy) => copy,
        };

        let kept = command
            .in_repository(move |repo| Ok(copy.settle(repo)))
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
            Self::Copy => {
                Err(stopped_or(pulled, Code::PullKeptCopy).with_pull_safety_copy(MESSAGE))
            }
            Self::NoCopy(refused) => Err(stopped_or(pulled, Code::PullWithoutCopy)
                .with_pull_safety_copy_refused(refused.message)),
        }
    }
}

fn stopped_or(pulled: Result<(), TrunkError>, finished_code: Code) -> TrunkError {
    pulled
        .err()
        .unwrap_or_else(|| TrunkError::new(finished_code, "The pull finished."))
}
