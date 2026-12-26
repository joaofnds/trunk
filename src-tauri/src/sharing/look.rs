use std::io::ErrorKind;
use std::path::Path;

use trunk_git::error::{Code, TrunkError};

use super::agent::{self, TARGET};
use super::host::Places;
use super::state::Kind;
use super::system::{Listener, System};
use crate::off_the_runtime::off_the_runtime;
use crate::serve::accounts::{OthersSignIn, SignIns};
use crate::serve::secret::Secret;
use crate::tailscale::Status;

pub(super) async fn look(system: &impl System, places: &Places) -> Seen {
    let ((tailscale, mapping), sign_ins, loaded, disabled, listener, plist, admitted) = tokio::join!(
        tailnet(system),
        system.sign_ins(),
        system.loaded(),
        system.disabled(),
        listener(system),
        launch_agent(&places.plist),
        admitted_target(&places.secret),
    );

    let mut reasons = kept_by_tailscale(&tailscale);
    reasons.extend(kept_by_sign_ins(sign_ins));
    reasons.extend(places.cannot_share.clone());
    let mapping = told(mapping, &mut reasons);
    let loaded = told(loaded, &mut reasons);
    let disabled = told(disabled, &mut reasons);
    let listener = told(listener, &mut reasons);
    let plist = told(plist, &mut reasons);
    let admitted = told(admitted, &mut reasons);

    let named = plist.as_deref().and_then(agent::program_of);
    let trunks_listener = loaded && is_trunks(&listener, places, named.as_deref());

    Seen {
        squatter: if trunks_listener {
            None
        } else {
            squatter(listener)
        },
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

pub(super) struct Seen {
    pub(super) reasons: Vec<String>,
    pub(super) tailnet_name: Option<String>,
    plist: bool,
    loaded: bool,
    disabled: bool,
    trunks_listener: bool,
    pub(super) squatter: Option<String>,
    pub(super) mapping: Option<String>,
    trunks_mapping: bool,
    mapped_to_admitted: bool,
}

impl Seen {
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

async fn admitted_target(secret: &Path) -> Result<Option<String>, TrunkError> {
    let secret = secret.to_owned();

    off_the_runtime(move || Ok(Secret::read(&secret).map(|secret| secret.target(TARGET)))).await
}

async fn launch_agent(plist: &Path) -> Result<Option<Vec<u8>>, TrunkError> {
    let plist = plist.to_owned();

    off_the_runtime(move || match std::fs::read(&plist) {
        Ok(written) => Ok(Some(written)),
        Err(absent) if absent.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(TrunkError::new(
            Code::IoError,
            format!(
                "the launch agent {} could not be read: {error}",
                plist.display()
            ),
        )),
    })
    .await
}

fn told<T: Default>(answer: Result<T, TrunkError>, reasons: &mut Vec<String>) -> T {
    answer.unwrap_or_else(|error| {
        reasons.push(error.message);
        T::default()
    })
}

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

async fn listener(system: &impl System) -> Result<Listener, TrunkError> {
    let listener = system.listener().await?;
    if listener == Listener::Nobody && system.port_answers().await {
        return Ok(Listener::Unseen("a process of another account".to_owned()));
    }

    Ok(listener)
}

fn is_trunks(listener: &Listener, places: &Places, named: Option<&Path>) -> bool {
    match listener {
        Listener::Program(program) => program == &places.program || named == Some(program),
        _ => false,
    }
}

fn squatter(listener: Listener) -> Option<String> {
    match listener {
        Listener::Program(program) => Some(program.display().to_string()),
        Listener::Unseen(what) => Some(what),
        Listener::Nobody => None,
    }
}
