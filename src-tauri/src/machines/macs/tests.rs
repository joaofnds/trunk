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
