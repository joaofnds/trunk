//! The user's other Macs, as the window lists them to open a repository on one.

use std::io;

use serde::Serialize;

use crate::tailscale::{Mac, Status};

/// The user's other Macs, or why this Mac lists none.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Macs {
    /// No Tailscale client is installed here.
    NoTailscale,
    /// Tailscale here is not connected, or could not say how it stands, in its words.
    Off { why: String },
    /// This Mac is tagged in Tailscale, so it belongs to no login and no Mac is its own.
    Tagged,
    /// The tailnet does not name its machines through `MagicDNS`, so no Mac can be
    /// reached by name.
    NoMagicDns,
    /// The other Macs signed in with this Mac's login, and whether the tailnet lets
    /// this Mac have HTTPS certificates, which no Mac can share without.
    Listed { macs: Vec<Mac>, https: bool },
}

impl Macs {
    /// What this Mac lists from the `status` its Tailscale client gave, `None` when
    /// it has no client.
    #[must_use]
    pub fn of(status: Option<io::Result<Status>>) -> Self {
        match status {
            None => Self::NoTailscale,
            Some(Err(failure)) => Self::Off {
                why: failure.to_string(),
            },
            Some(Ok(status)) if status.login.is_none() => Self::Tagged,
            Some(Ok(status)) if !status.magic_dns => Self::NoMagicDns,
            Some(Ok(status)) => Self::Listed {
                macs: status.macs,
                https: status.https,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn status() -> Status {
        Status {
            login: Some("ada@example.com".into()),
            name: "delta.tail1234.ts.net".into(),
            suffix: "tail1234.ts.net".into(),
            machines: HashMap::new(),
            addresses: Vec::new(),
            magic_dns: true,
            https: true,
            macs: vec![Mac {
                name: "m5p".into(),
                online: true,
                last_seen: None,
            }],
        }
    }

    #[test]
    fn a_mac_on_a_tailnet_that_names_its_machines_lists_its_other_macs() {
        assert_eq!(
            Macs::of(Some(Ok(status()))),
            Macs::Listed {
                macs: vec![Mac {
                    name: "m5p".into(),
                    online: true,
                    last_seen: None
                }],
                https: true,
            }
        );
    }

    #[test]
    fn a_mac_with_no_tailscale_lists_none() {
        assert_eq!(Macs::of(None), Macs::NoTailscale);
    }

    #[test]
    fn a_mac_whose_tailscale_cannot_say_lists_none_and_says_why() {
        let failure = io::Error::new(
            io::ErrorKind::NotConnected,
            "Tailscale is not connected on this machine",
        );

        assert_eq!(
            Macs::of(Some(Err(failure))),
            Macs::Off {
                why: "Tailscale is not connected on this machine".into()
            }
        );
    }

    #[test]
    fn a_tagged_mac_has_no_macs_of_its_own() {
        let tagged = Status {
            login: None,
            ..status()
        };

        assert_eq!(Macs::of(Some(Ok(tagged))), Macs::Tagged);
    }

    #[test]
    fn a_tailnet_that_does_not_name_its_machines_reaches_none() {
        let unnamed = Status {
            magic_dns: false,
            ..status()
        };

        assert_eq!(Macs::of(Some(Ok(unnamed))), Macs::NoMagicDns);
    }

    #[test]
    fn a_mac_without_certificates_still_lists_its_macs_and_says_so() {
        let uncertified = Status {
            https: false,
            ..status()
        };

        assert!(matches!(
            Macs::of(Some(Ok(uncertified))),
            Macs::Listed { https: false, ref macs } if macs.len() == 1
        ));
    }
}
