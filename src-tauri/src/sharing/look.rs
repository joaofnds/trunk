use std::io::ErrorKind;
use std::path::Path;

use trunk_git::error::{Code, TrunkError};

use super::agent::{self, TARGET};
use super::host::Places;
use super::state::Kind;
use super::system::{Listener, System};
use crate::off_the_runtime::off_the_runtime;
use crate::serve::SERVE_PORT;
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
    let port = if loaded && is_trunks(&listener, places, named.as_deref()) {
        Port::Trunks
    } else {
        port_of(listener)
    };

    Seen {
        reasons,
        tailnet_name: tailscale.ok().map(|status| status.name),
        plist: plist.is_some(),
        loaded,
        disabled,
        port,
        mapping: serve_mapping(mapping, admitted.as_deref()),
    }
}

pub(super) struct Seen {
    reasons: Vec<String>,
    pub(super) tailnet_name: Option<String>,
    plist: bool,
    loaded: bool,
    disabled: bool,
    port: Port,
    mapping: ServeMapping,
}

/// Who listens on the port that Trunk's listener takes.
enum Port {
    Free,
    Trunks,
    TakenBy(String),
}

/// Where Tailscale Serve sends what reaches the sharing port.
enum ServeMapping {
    Nowhere,
    /// To the listener, which admits it only behind the secret written for it.
    TheListener {
        admitted: bool,
    },
    Elsewhere(String),
}

impl Seen {
    pub(super) fn any_piece(&self) -> bool {
        self.pieces().contains(&true)
    }

    const fn pieces(&self) -> [bool; 4] {
        [
            self.plist,
            self.loaded,
            matches!(self.port, Port::Trunks),
            matches!(self.mapping, ServeMapping::TheListener { .. }),
        ]
    }

    pub(super) async fn kind(self, places: &Places) -> Kind {
        let pieces = self.pieces();
        let admitted = matches!(self.mapping, ServeMapping::TheListener { admitted: true });
        let port_free = matches!(self.port, Port::Free);

        if !self.reasons.is_empty() {
            return Kind::Unavailable {
                reasons: self.reasons,
            };
        }

        if let ServeMapping::Elsewhere(mapping) = self.mapping {
            return Kind::BlockedByMapping {
                port: SERVE_PORT,
                mapping,
            };
        }

        if let Port::TakenBy(squatter) = self.port {
            return Kind::BlockedBySquatter { squatter };
        }

        if self.disabled {
            return Kind::TurnedOffInLoginItems;
        }

        if pieces == [false; 4] {
            return Kind::Off;
        }

        if pieces == [true; 4] && admitted {
            return Kind::On;
        }

        if self.plist && admitted && port_free {
            let reason = places.last_reason().await;
            return Kind::OnNotAnswering {
                stopped: reason.unwrap_or_else(|| "the listener stopped".to_owned()),
            };
        }

        Kind::PartlyOn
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

fn port_of(listener: Listener) -> Port {
    match listener {
        Listener::Program(program) => Port::TakenBy(program.display().to_string()),
        Listener::Unseen(what) => Port::TakenBy(what),
        Listener::Nobody => Port::Free,
    }
}

fn serve_mapping(mapping: Option<String>, admitted: Option<&str>) -> ServeMapping {
    match mapping {
        None => ServeMapping::Nowhere,
        Some(target) if agent::is_the_listener(&target) => ServeMapping::TheListener {
            admitted: admitted == Some(target.as_str()),
        },
        Some(target) => ServeMapping::Elsewhere(target),
    }
}
