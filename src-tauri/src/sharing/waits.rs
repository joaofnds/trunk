use std::future::Future;

use trunk_git::error::TrunkError;

use super::system::System;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wait {
    Stopping,
    Listening,
}

pub(crate) struct Waits<LookAgain, Deadline> {
    pub look_again: LookAgain,
    pub deadline: Deadline,
}

impl<LookAgain, Deadline, Paused, Expired> Waits<LookAgain, Deadline>
where
    LookAgain: Fn() -> Paused + Sync,
    Deadline: Fn(Wait) -> Expired + Sync,
    Paused: Future<Output = ()> + Send,
    Expired: Future<Output = ()> + Send,
{
    pub(super) async fn released(&self, system: &impl System) -> Result<bool, TrunkError> {
        let unloaded = move || async move { Ok(!system.loaded().await?) };

        self.until(Wait::Stopping, unloaded).await
    }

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
