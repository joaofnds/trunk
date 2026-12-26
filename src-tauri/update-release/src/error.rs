use std::fmt;

use crate::Target;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Version(String),
    UnknownTarget(String),
    PublicKey,
    TooLarge(Target),
    Signature(Target),
    SignedForAnother(Target),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Version(text) => write!(formatter, "{text} is not a stable version"),
            Self::UnknownTarget(name) => write!(formatter, "no release is published for {name}"),
            Self::PublicKey => write!(
                formatter,
                "the updater's public key is missing or malformed"
            ),
            Self::TooLarge(target) => {
                write!(
                    formatter,
                    "the {} package is larger than the app downloads",
                    target.name()
                )
            }
            Self::Signature(target) => write!(
                formatter,
                "the {} package is not signed with the key the app trusts",
                target.name()
            ),
            Self::SignedForAnother(target) => write!(
                formatter,
                "the {} package is signed as another package or version",
                target.name()
            ),
        }
    }
}

impl std::error::Error for Error {}
