use std::{error, fmt, io};

#[derive(Debug)]
pub(crate) enum NoStatus {
    OutOfTime,
    Starting,
    NotConnected,
    NotUnderstood(serde_json::Error),
    NotRun(io::Error),
    Failed(String),
}

impl NoStatus {
    #[must_use]
    pub(crate) const fn may_pass(&self) -> bool {
        matches!(self, Self::OutOfTime | Self::Starting)
    }
}

impl fmt::Display for NoStatus {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfTime => {
                formatter.write_str("Tailscale on this machine did not answer in time")
            }
            Self::Starting => formatter.write_str("Tailscale on this machine is still starting"),
            Self::NotConnected => formatter.write_str("Tailscale is not connected on this machine"),
            Self::NotUnderstood(error) => write!(
                formatter,
                "Tailscale on this machine said something Trunk does not understand: {error}"
            ),
            Self::NotRun(error) => write!(
                formatter,
                "Tailscale could not be run on this machine: {error}"
            ),
            Self::Failed(why) => write!(formatter, "Tailscale on this machine failed: {why}"),
        }
    }
}

impl error::Error for NoStatus {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::NotUnderstood(error) => Some(error),
            Self::NotRun(error) => Some(error),
            _ => None,
        }
    }
}
