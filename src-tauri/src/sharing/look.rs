//! A look at each piece of sharing on the Mac, and at what keeps the Mac from sharing.

use std::path::Path;

use trunk_git::error::TrunkError;

use super::agent::{self, TARGET};
use super::host::Places;
use super::state::Kind;
use super::system::{Listener, System};
use crate::serve::accounts::{OthersSignIn, SignIns};
use crate::serve::secret::Secret;
use crate::tailscale::Status;

/// Look at each piece of sharing on the Mac `system` reads, with its files at
/// `places`, and at what keeps this Mac from sharing.
///
/// Each piece is asked of a program of its own, so they are asked at the same time.
pub(super) async fn look(system: &impl System, places: &Places) -> Seen {
    let ((tailscale, mapping), sign_ins, loaded, disabled, listener) = tokio::join!(
        tailnet(system),
        system.sign_ins(),
        system.loaded(),
        system.disabled(),
        listener(system),
    );

    let mut reasons = kept_by_tailscale(&tailscale);
    reasons.extend(kept_by_sign_ins(sign_ins));
    reasons.extend(places.cannot_share.clone());
    let mapping = told(mapping, &mut reasons);
    let loaded = told(loaded, &mut reasons);
    let disabled = told(disabled, &mut reasons);
    let listener = told(listener, &mut reasons);

    let plist = std::fs::read(&places.plist).ok();
    let named = plist.as_deref().and_then(agent::program_of);
    let trunks_listener = loaded && is_trunks(&listener, places, named.as_deref());
    let admitted = Secret::read(&places.secret).map(|secret| secret.target(TARGET));

    Seen {
        squatter: squatter(listener, trunks_listener),
        trunks_mapping: mapping.as_deref().is_some_and(agent::is_the_listener),
        mapped_to_admitted: mapping.is_some() && mapping == admitted,
        reasons,
        tailnet_name: tailscale.ok().map(|status| status.name),
        plist: plist.is_some(),
        loaded,
        disabled,
        trunks_listener,
        mapping,
    }
}

/// What a look at the Mac found of sharing, before it is read as a state.
pub(super) struct Seen {
    /// Why this Mac cannot share, one for each cause, a look that failed among them.
    pub(super) reasons: Vec<String>,
    /// This Mac's name on its tailnet, when Tailscale says it.
    pub(super) tailnet_name: Option<String>,
    plist: bool,
    loaded: bool,
    disabled: bool,
    /// Whether the job launchd holds runs the listener on the port.
    trunks_listener: bool,
    /// What else holds the listener's port.
    pub(super) squatter: Option<String>,
    pub(super) mapping: Option<String>,
    /// Whether the port maps to Trunk's listener, behind any secret.
    trunks_mapping: bool,
    /// Whether it maps to the listener behind the secret the listener admits by.
    mapped_to_admitted: bool,
}

impl Seen {
    /// The pieces sharing is made of, each there or not.
    pub(super) const fn pieces(&self) -> [bool; 4] {
        [
            self.plist,
            self.loaded,
            self.trunks_listener,
            self.trunks_mapping,
        ]
    }

    pub(super) fn kind(&self) -> Kind {
        let pieces = self.pieces();

        if !self.reasons.is_empty() {
            Kind::Unavailable
        } else if self.mapping.is_some() && !self.trunks_mapping {
            Kind::BlockedByMapping
        } else if self.squatter.is_some() {
            Kind::BlockedBySquatter
        } else if self.disabled {
            Kind::TurnedOffInLoginItems
        } else if pieces.iter().all(|piece| !piece) {
            Kind::Off
        } else if pieces.iter().all(|piece| *piece) && self.mapped_to_admitted {
            Kind::On
        } else if self.plist && self.mapped_to_admitted && !self.trunks_listener {
            Kind::OnNotAnswering
        } else {
            Kind::PartlyOn
        }
    }
}

/// How this Mac stands on its tailnet, and what Serve maps the sharing port to, which
/// a Mac whose Tailscale does not answer is not asked.
async fn tailnet(
    system: &impl System,
) -> (
    Result<Status, TrunkError>,
    Result<Option<String>, TrunkError>,
) {
    let tailscale = system.tailscale().await;
    let mapping = match tailscale {
        Ok(_) => system.mapping().await,
        Err(_) => Ok(None),
    };

    (tailscale, mapping)
}

/// What `answer` tells, or nothing found and why it could not be told added to
/// `reasons`.
fn told<T: Default>(answer: Result<T, TrunkError>, reasons: &mut Vec<String>) -> T {
    answer.unwrap_or_else(|error| {
        reasons.push(error.message);
        T::default()
    })
}

/// Why this Mac cannot share, as far as its tailnet goes.
fn kept_by_tailscale(tailscale: &Result<Status, TrunkError>) -> Vec<String> {
    let status = match tailscale {
        Ok(status) => status,
        Err(error) => return vec![error.message.clone()],
    };

    [
        (
            status.login.is_none(),
            "this Mac is tagged in Tailscale, so it belongs to no login",
        ),
        (!status.magic_dns, "MagicDNS is off for this tailnet"),
        (!status.https, "HTTPS certificates are off for this tailnet"),
    ]
    .into_iter()
    .filter(|(kept, _)| *kept)
    .map(|(_, why)| why.to_owned())
    .collect()
}

/// Why this Mac cannot share, as far as who signs in to it goes.
fn kept_by_sign_ins(sign_ins: Result<SignIns, TrunkError>) -> Option<String> {
    match sign_ins.map(|sign_ins| sign_ins.others()) {
        Err(error) => Some(error.message),
        Ok(None) => None,
        Ok(Some(OthersSignIn::Accounts(names))) => Some(format!(
            "more than one account can sign in to this Mac: {}",
            names.join(", ")
        )),
        Ok(Some(others @ OthersSignIn::Directories(_))) => Some(others.to_string()),
    }
}

/// Who listens on the listener's port, in this account or another.
async fn listener(system: &impl System) -> Result<Listener, TrunkError> {
    let listener = system.listener().await?;
    if listener == Listener::Nobody && system.port_answers().await {
        return Ok(Listener::Unseen("a process of another account".to_owned()));
    }

    Ok(listener)
}

/// Whether `listener` runs this Trunk's program, or the program the plist names
/// when it is `named`.
fn is_trunks(listener: &Listener, places: &Places, named: Option<&Path>) -> bool {
    match listener {
        Listener::Program(program) => program == &places.program || named == Some(program),
        _ => false,
    }
}

/// What holds the listener's port when it is not Trunk's listener.
fn squatter(listener: Listener, trunks_listener: bool) -> Option<String> {
    match listener {
        Listener::Program(program) if !trunks_listener => Some(program.display().to_string()),
        Listener::Unseen(what) => Some(what),
        Listener::Program(_) | Listener::Nobody => None,
    }
}
