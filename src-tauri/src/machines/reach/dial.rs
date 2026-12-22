use std::io;
use std::sync::Arc;

use rustls::ClientConfig;
use rustls::pki_types::{CertificateDer, ServerName};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_tungstenite::tungstenite;

use super::carrier::Socket;
use super::failure::{
    Unreached, could_not_be_reached, needing_a_change, needing_a_change_as, passing, passing_as,
};
#[cfg(feature = "test-util")]
use super::stand_in::StandIn;
use crate::serve::{SERVE_PORT, wire};
use crate::tailscale::Tailscale;

/// Open a WebSocket to the Trunk on `machine`, through Serve on its name on the
/// tailnet, trusting the certificate Serve answers with as the system trusts it.
pub(super) async fn dial(
    tailscale: &Tailscale,
    #[cfg(feature = "test-util")] stand_in: &StandIn,
    machine: &str,
) -> io::Result<Socket> {
    if !is_a_machine_name(machine) {
        return Err(needing_a_change("it is no name a machine can have"));
    }
    let status = tailscale.status().await.map_err(|failure| {
        if crate::tailscale::may_pass(&failure) {
            failure
        } else {
            needing_a_change(&failure.to_string())
        }
    })?;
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
            needing_a_change_as("Trunk is not sharing there", Unreached::NotSharing)
        } else {
            could_not_be_reached()
        }
    })?;

    upgrade(tcp, &name, trusting(roots)?).await
}

/// The WebSocket to Trunk that Serve at `name` forwards, over `tcp`, once Serve's
/// certificate is one `trusted` trusts.
async fn upgrade(tcp: TcpStream, name: &str, trusted: ClientConfig) -> io::Result<Socket> {
    let server = ServerName::try_from(name.to_owned())
        .map_err(|_| needing_a_change(&format!("{name} is no name a machine can have")))?;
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

/// What trusts a certificate the system trusts, or one of `roots` signed.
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

/// Why the upgrade `failure` ended, in words a user is shown.
pub(super) fn refused(failure: &tungstenite::Error) -> io::Error {
    let tungstenite::Error::Http(response) = failure else {
        return could_not_be_reached();
    };

    match response.status().as_u16() {
        403 => {
            needing_a_change("it lets in only devices signed in to Tailscale with its own login")
        }
        502 => needing_a_change_as(
            "Trunk's background service there stopped",
            Unreached::NotServing,
        ),
        429 => needing_a_change_as(
            "Trunk there serves as many windows as it can at once, so close one of them",
            Unreached::Full,
        ),
        503 => passing_as(
            "Tailscale there did not say who may come in, or Trunk there is stopping",
            Unreached::Busy,
        ),
        404 => passing_as(
            "it answered 404 where Trunk was expected",
            Unreached::BrokenSharing,
        ),
        status => passing(&format!("it answered {status} where Trunk was expected")),
    }
}

/// Whether `machine` can be a machine's short name on a tailnet: a DNS label of
/// letters, digits and hyphens, neither starting nor ending with a hyphen.
fn is_a_machine_name(machine: &str) -> bool {
    (1..=63).contains(&machine.len())
        && machine
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        && !machine.starts_with('-')
        && !machine.ends_with('-')
}

#[cfg(test)]
mod tests;
