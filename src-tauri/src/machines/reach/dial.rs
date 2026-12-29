use std::io;
use std::sync::Arc;

use rustls::ClientConfig;
use rustls::pki_types::{CertificateDer, ServerName};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_tungstenite::tungstenite;

use super::carrier::Socket;
use super::failure::{Failure, Unreached};
#[cfg(feature = "test-util")]
use super::stand_in::StandIn;
use crate::serve::{SERVE_PORT, wire};
use crate::tailscale::Tailscale;

pub(super) async fn dial(
    tailscale: &Tailscale,
    #[cfg(feature = "test-util")] stand_in: &StandIn,
    machine: &str,
) -> Result<Socket, Failure> {
    if !is_a_machine_name(machine) {
        return Err(needing_a_change("it is no name a machine can have"));
    }

    let status = tailscale.status().await?;
    let name = format!("{machine}.{}", status.suffix);
    if name.eq_ignore_ascii_case(&status.name) {
        return Err(needing_a_change(
            "it is this machine, whose repositories open here without the tailnet",
        ));
    }

    match status.is_own(machine) {
        Some(true) => {}
        Some(false) if status.login.is_none() => {
            return Err(needing_a_change(
                "this machine is tagged in Tailscale, so no machine is its own",
            ));
        }
        Some(false) => {
            return Err(needing_a_change(
                "it is not signed in to Tailscale with this machine's login",
            ));
        }
        None => return Err(needing_a_change("the tailnet has no machine by that name")),
    }

    #[cfg(feature = "test-util")]
    let (address, roots) = (stand_in.address(&name), stand_in.roots()?);
    #[cfg(not(feature = "test-util"))]
    let (address, roots) = (format!("{name}:{SERVE_PORT}"), Vec::new());
    let tcp = TcpStream::connect(address).await.map_err(|failure| {
        if failure.kind() == io::ErrorKind::ConnectionRefused {
            Failure::needing_a_change("Trunk is not sharing there", Unreached::NotSharing)
        } else {
            could_not_be_reached()
        }
    })?;

    upgrade(tcp, &name, trusting(roots)?).await
}

async fn upgrade(tcp: TcpStream, name: &str, trusted: ClientConfig) -> Result<Socket, Failure> {
    let server = ServerName::try_from(name.to_owned()).map_err(|error| {
        needing_a_change(&format!("{name} is no name a machine can have: {error}"))
    })?;
    let tls = TlsConnector::from(Arc::new(trusted))
        .connect(server, tcp)
        .await
        .map_err(|failure| {
            let untrusted = failure
                .get_ref()
                .and_then(|inner| inner.downcast_ref::<rustls::Error>())
                .is_some_and(|tls| matches!(tls, rustls::Error::InvalidCertificate(_)));
            if untrusted {
                needing_a_change("it answered with a certificate this machine does not trust")
            } else {
                could_not_be_reached()
            }
        })?;

    let (socket, _) = tokio_tungstenite::client_async_with_config(
        format!("wss://{name}:{SERVE_PORT}/"),
        tls,
        Some(wire::carrying()),
    )
    .await
    .map_err(|failure| refused(&failure))?;

    Ok(socket)
}

fn trusting(roots: Vec<CertificateDer<'static>>) -> io::Result<ClientConfig> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let verifier =
        rustls_platform_verifier::Verifier::new_with_extra_roots(roots, Arc::clone(&provider))
            .map_err(io::Error::other)?;

    Ok(ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(io::Error::other)?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth())
}

pub(super) fn refused(failure: &tungstenite::Error) -> Failure {
    let tungstenite::Error::Http(response) = failure else {
        return could_not_be_reached();
    };

    match response.status().as_u16() {
        403 => {
            needing_a_change("it lets in only devices signed in to Tailscale with its own login")
        }
        502 => Failure::needing_a_change(
            "Trunk's background service there stopped",
            Unreached::NotServing,
        ),
        429 => Failure::needing_a_change(
            "Trunk there serves as many windows as it can at once, so close one of them",
            Unreached::Full,
        ),
        503 => Failure::passing(
            "Tailscale there did not say who may come in, or Trunk there is stopping",
            Unreached::Busy,
        ),
        404 => Failure::passing(
            "it answered 404 where Trunk was expected",
            Unreached::BrokenSharing,
        ),
        status => Failure::passing(
            format!("it answered {status} where Trunk was expected"),
            Unreached::Other,
        ),
    }
}

fn needing_a_change(why: &str) -> Failure {
    Failure::needing_a_change(why, Unreached::Other)
}

fn could_not_be_reached() -> Failure {
    Failure::passing("it could not be reached", Unreached::Other)
}

fn is_a_machine_name(machine: &str) -> bool {
    const LONGEST_DNS_LABEL: usize = 63;

    (1..=LONGEST_DNS_LABEL).contains(&machine.len())
        && machine
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        && !machine.starts_with('-')
        && !machine.ends_with('-')
}

#[cfg(test)]
mod tests;
