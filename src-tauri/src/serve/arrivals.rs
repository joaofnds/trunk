use std::io;
use std::sync::Arc;

use super::deadlines::{Deadline, Deadlines};
use super::refusals::Refusals;

pub(crate) struct Arrivals<Accept> {
    accept: Accept,
    deadlines: Deadlines,
    refusals: Arc<Refusals>,
    failing: bool,
}

impl<Accept, Connection> Arrivals<Accept>
where
    Accept: AsyncFnMut() -> io::Result<Connection>,
{
    pub(super) const fn new(accept: Accept, deadlines: Deadlines, refusals: Arc<Refusals>) -> Self {
        Self {
            accept,
            deadlines,
            refusals,
            failing: false,
        }
    }

    /// The next connection. Of failures in a row only the first is logged, so a lasting
    /// one does not push every refusal out of the log.
    pub(super) async fn next(&mut self) -> Connection {
        loop {
            match (self.accept)().await {
                Ok(connection) => {
                    self.failing = false;

                    return connection;
                }
                Err(error) => self.wait_out(&error).await,
            }
        }
    }

    async fn wait_out(&mut self, error: &io::Error) {
        if !self.failing {
            self.refusals
                .record(format!("could not take a connection: {error}"))
                .await;
        }
        self.failing = true;

        self.deadlines.passed(Deadline::Retry).await;
    }
}

#[cfg(test)]
mod tests;
