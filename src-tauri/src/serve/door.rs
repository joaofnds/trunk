use super::accounts::OthersSignIn;
use super::secret::Secret;
use crate::tailscale::Status;

/// The header Tailscale Serve sets to the login of the device a request came from,
/// replacing any copy the device sent. A tagged device gets none.
const LOGIN: &str = "tailscale-user-login";

/// The header Tailscale Serve sets to the tailnet address of the device a request came
/// from, replacing any copy the device sent.
const SOURCE: &str = "x-forwarded-for";

pub(crate) const LONGEST_HEAD: usize = 16 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum ConnectionRefusal {
    NotThroughServe,
    NotAnUpgrade,
    NotTheOwner,
    /// A web page made the request. Serve names the login of the device the page is
    /// open on, so the page would act as the owner, and every browser marks the
    /// upgrade a page makes with the page's origin, which Trunk's own viewer never
    /// sends.
    FromAWebPage,
    FromThisMachine,
    NoStatus,
    NoAccounts,
    OthersSignIn(OthersSignIn),
    Full,
    Updated,
    Ending,
}

impl std::fmt::Display for ConnectionRefusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let why = match self {
            Self::NotThroughServe => "it did not come through Tailscale Serve",
            Self::NotAnUpgrade => "it was no WebSocket upgrade",
            Self::NotTheOwner => "it came from no device signed in with this machine's login",
            Self::FromAWebPage => "a web page made it",
            Self::FromThisMachine => "it came from no other machine",
            Self::NoStatus => "Tailscale on this machine could not say how it stands",
            Self::NoAccounts => "this Mac's accounts could not be read",
            Self::OthersSignIn(others) => return others.fmt(formatter),
            Self::Full => "as many sessions run as the listener runs at once",
            Self::Updated => "Trunk was updated, so the listener starts again",
            Self::Ending => "the listener is ending",
        };

        formatter.write_str(why)
    }
}

impl ConnectionRefusal {
    #[must_use]
    pub(super) const fn response(&self) -> &'static str {
        match self {
            Self::NotThroughServe => {
                "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            }
            Self::NotAnUpgrade => {
                "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            }
            Self::NotTheOwner | Self::FromAWebPage | Self::FromThisMachine => {
                "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            }
            Self::Full => {
                "HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            }
            Self::NoStatus
            | Self::NoAccounts
            | Self::OthersSignIn(_)
            | Self::Updated
            | Self::Ending => {
                "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Upgrade {
    key: String,
    host: String,
    login: String,
    source: std::net::IpAddr,
}

impl Upgrade {
    /// The upgrade the head `head` asks for, through a path that starts with
    /// `secret`. What can be refused without knowing how this machine stands is
    /// refused here, so that nothing else is asked, and a request without the
    /// secret is refused before anything else of it is read.
    pub(super) fn read(head: &[u8], secret: Option<&Secret>) -> Result<Self, ConnectionRefusal> {
        let mut headers = [httparse::EMPTY_HEADER; 64];
        let mut request = httparse::Request::new(&mut headers);
        let Ok(httparse::Status::Complete(_)) = request.parse(head) else {
            return Err(ConnectionRefusal::NotAnUpgrade);
        };

        let through_serve = secret
            .zip(request.path)
            .is_some_and(|(secret, path)| secret.admits(path));
        if !through_serve {
            return Err(ConnectionRefusal::NotThroughServe);
        }

        let key = upgrade_key(&request).ok_or(ConnectionRefusal::NotAnUpgrade)?;
        if has(&request, "origin") {
            return Err(ConnectionRefusal::FromAWebPage);
        }

        let host = header(&request, "host").ok_or(ConnectionRefusal::NotTheOwner)?;
        let login = header(&request, LOGIN).ok_or(ConnectionRefusal::NotTheOwner)?;
        let source = header(&request, SOURCE)
            .and_then(|source| source.parse().ok())
            .ok_or(ConnectionRefusal::FromThisMachine)?;

        Ok(Self {
            key: key.to_owned(),
            host: host
                .rsplit_once(':')
                .map_or(host, |(name, _port)| name)
                .to_owned(),
            login: decoded(login),
            source,
        })
    }

    /// The response that lets the upgrade in when it names this machine, which stands
    /// as `own` says, and comes from its owner on another machine. A machine with no
    /// login, a tagged one, has no owner to let in, and one whose own addresses are
    /// unknown cannot tell another machine from itself.
    pub(super) fn answer(&self, own: &Status) -> Result<String, ConnectionRefusal> {
        if own.addresses.is_empty() {
            return Err(ConnectionRefusal::NoStatus);
        }

        let source = self.source.to_canonical();
        if own.addresses.iter().any(|own| own.to_canonical() == source) {
            return Err(ConnectionRefusal::FromThisMachine);
        }

        let is_from_the_owner = self.host.eq_ignore_ascii_case(&own.name)
            && own.login.as_deref() == Some(self.login.as_str());
        if !is_from_the_owner {
            return Err(ConnectionRefusal::NotTheOwner);
        }

        Ok(format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
            tokio_tungstenite::tungstenite::handshake::derive_accept_key(self.key.as_bytes())
        ))
    }
}

fn upgrade_key<'head>(request: &httparse::Request<'_, 'head>) -> Option<&'head str> {
    let is_upgrade = request.method == Some("GET")
        && header(request, "upgrade").is_some_and(|value| value.eq_ignore_ascii_case("websocket"))
        && header(request, "connection").is_some_and(|value| {
            value
                .split(',')
                .any(|token| token.trim().eq_ignore_ascii_case("upgrade"))
        })
        && header(request, "sec-websocket-version") == Some("13");

    header(request, "sec-websocket-key").filter(|_| is_upgrade)
}

fn has(request: &httparse::Request<'_, '_>, name: &str) -> bool {
    request
        .headers
        .iter()
        .any(|header| header.name.eq_ignore_ascii_case(name))
}

/// The value of the one header `name` names, or `None` when there is none or more
/// than one, since two copies of a header that decides admission say nothing.
fn header<'head>(request: &httparse::Request<'_, 'head>, name: &str) -> Option<&'head str> {
    let mut named = request
        .headers
        .iter()
        .filter(|header| header.name.eq_ignore_ascii_case(name));
    let first = named.next()?;
    if named.next().is_some() {
        return None;
    }

    std::str::from_utf8(first.value).ok().map(str::trim)
}

/// `value` as Tailscale meant it. Tailscale writes a value that is not plain ASCII as
/// an RFC 2047 encoded word in UTF-8 with the Q encoding, and every other value as it
/// is.
fn decoded(value: &str) -> String {
    let encoded = value
        .strip_prefix("=?")
        .and_then(|rest| rest.strip_suffix("?="))
        .and_then(|rest| {
            let (charset, rest) = rest.split_once('?')?;
            let (encoding, text) = rest.split_once('?')?;
            (charset.eq_ignore_ascii_case("utf-8") && encoding.eq_ignore_ascii_case("q"))
                .then_some(text)
        });
    let Some(text) = encoded else {
        return value.to_owned();
    };

    q_decoded(text).unwrap_or_else(|| value.to_owned())
}

fn q_decoded(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.bytes();
    while let Some(byte) = rest.next() {
        match byte {
            b'_' => bytes.push(b' '),
            b'=' => {
                let pair = [rest.next()?, rest.next()?];
                let hex = std::str::from_utf8(&pair).ok()?;
                bytes.push(u8::from_str_radix(hex, 16).ok()?);
            }
            byte => bytes.push(byte),
        }
    }

    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests;
