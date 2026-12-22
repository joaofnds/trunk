//! The waits a Turn On and a Turn Off make on the listener.

use std::future::Future;

use trunk_git::error::TrunkError;

use super::system::System;

/// What a step waits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wait {
    /// The listener's process ending, once launchd was told to stop it.
    Stopping,
    /// The listener answering, once launchd started it.
    Listening,
}

/// How a step paces its looks at what it waits on, and when it gives up.
pub(crate) struct Waits<LookAgain, Deadline> {
    /// Passes between two looks.
    pub look_again: LookAgain,
    /// Passes when the wait it is asked for is over, counted from when it is asked.
    pub deadline: Deadline,
}

impl<LookAgain, Deadline, Paused, Expired> Waits<LookAgain, Deadline>
where
    LookAgain: Fn() -> Paused + Sync,
    Deadline: Fn(Wait) -> Expired + Sync,
    Paused: Future<Output = ()> + Send,
    Expired: Future<Output = ()> + Send,
{
    /// Whether launchd comes to release the listener's job, told to stop it, before
    /// the wait for it to stop is over.
    pub(super) async fn released(&self, system: &impl System) -> Result<bool, TrunkError> {
        let unloaded = move || async move { Ok(!system.loaded().await?) };

        self.until(Wait::Stopping, unloaded).await
    }

    /// Whether `looked` comes to say yes before `wait` is over, looking again each
    /// time `look_again` passes, or why a look could not tell.
    pub(super) async fn until<Looked>(
        &self,
        wait: Wait,
        looked: impl Fn() -> Looked + Send,
    ) -> Result<bool, TrunkError>
    where
        Looked: Future<Output = Result<bool, TrunkError>> + Send,
    {
        let expired = (self.deadline)(wait);
        tokio::pin!(expired);

        loop {
            if looked().await? {
                return Ok(true);
            }

            tokio::select! {
                biased;
                () = &mut expired => return Ok(false),
                () = (self.look_again)() => {}
            }
        }
    }
}
