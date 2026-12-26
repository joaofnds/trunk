use std::fmt;

use super::Ended;
use crate::serve::door::ConnectionRefusal;

pub(super) struct RefusedConnection {
    pub refusal: ConnectionRefusal,
    pub cause: Option<String>,
}

impl RefusedConnection {
    pub(super) fn ending(self) -> Option<Ended> {
        match self.refusal {
            ConnectionRefusal::Updated => Some(Ended::Replaced),
            ConnectionRefusal::OthersSignIn(others) => Some(Ended::OthersSignIn(others)),
            _ => None,
        }
    }
}

impl fmt::Display for RefusedConnection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.cause {
            Some(cause) => write!(formatter, "{}: {cause}", self.refusal),
            None => self.refusal.fmt(formatter),
        }
    }
}

impl From<ConnectionRefusal> for RefusedConnection {
    fn from(refusal: ConnectionRefusal) -> Self {
        Self {
            refusal,
            cause: None,
        }
    }
}
