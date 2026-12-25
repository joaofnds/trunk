use std::fmt;

use super::Ended;
use crate::serve::door::Refused;

pub(super) struct Refusal {
    pub refused: Refused,
    pub cause: Option<String>,
}

impl Refusal {
    pub(super) fn ending(self) -> Option<Ended> {
        match self.refused {
            Refused::Updated => Some(Ended::Replaced),
            Refused::OthersSignIn(others) => Some(Ended::OthersSignIn(others)),
            _ => None,
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.cause {
            Some(cause) => write!(formatter, "{}: {cause}", self.refused),
            None => self.refused.fmt(formatter),
        }
    }
}

impl From<Refused> for Refusal {
    fn from(refused: Refused) -> Self {
        Self {
            refused,
            cause: None,
        }
    }
}
