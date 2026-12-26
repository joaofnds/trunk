use std::future::Future;

use trunk_git::error::TrunkError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wait {
    Stopping,
    Listening,
}

pub(crate) struct Waits<LookAgain, Deadline> {
    pub look_again: LookAgain,
    pub deadline: Deadline,
}

/// When to look again at what was asked of the system, and when to stop looking.
pub(crate) trait Clock: Sync {
    fn look_again(&self) -> impl Future<Output = ()> + Send;
    fn deadline(&self, wait: Wait) -> impl Future<Output = ()> + Send;
}

impl<LookAgain, Deadline, Paused, Expired> Clock for Waits<LookAgain, Deadline>
where
    LookAgain: Fn() -> Paused + Sync,
    Deadline: Fn(Wait) -> Expired + Sync,
    Paused: Future<Output = ()> + Send,
    Expired: Future<Output = ()> + Send,
{
    fn look_again(&self) -> impl Future<Output = ()> + Send {
        (self.look_again)()
    }

    fn deadline(&self, wait: Wait) -> impl Future<Output = ()> + Send {
        (self.deadline)(wait)
    }
}

/// Whether `looked` came true before the deadline of `wait`.
pub(super) async fn until<Looked>(
    clock: &impl Clock,
    wait: Wait,
    looked: impl Fn() -> Looked + Send,
) -> Result<bool, TrunkError>
where
    Looked: Future<Output = Result<bool, TrunkError>> + Send,
{
    let expired = clock.deadline(wait);
    tokio::pin!(expired);

    loop {
        if looked().await? {
            return Ok(true);
        }

        tokio::select! {
            biased;
            () = &mut expired => return Ok(false),
            () = clock.look_again() => {}
        }
    }
}
