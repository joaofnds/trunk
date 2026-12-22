use crate::error::TrunkError;
use crate::fetch::unsupported;

#[derive(Debug, PartialEq, Eq)]
pub(in crate::fetch) struct SshAddress {
    pub(super) username: Option<String>,
    pub(super) hostname: String,
    pub(super) port: Option<String>,
    pub(super) path: String,
    pub(super) scp: bool,
}

impl SshAddress {
    pub(in crate::fetch) fn parse(url: &str) -> Result<Option<Self>, TrunkError> {
        let Some(Location {
            authority,
            path,
            scp,
        }) = Location::of(url)?
        else {
            return Ok(None);
        };
        let (username, host) = match authority.rsplit_once('@') {
            Some((username, host)) => (Some(username), host),
            None => (None, authority),
        };
        if username.is_some_and(|username| username.contains([':', '%'])) {
            return Err(unsupported(
                "SSH URLs with embedded passwords or escaped usernames require a manual fetch",
            ));
        }

        let (hostname, port) = split_port(host)?;
        if hostname.is_empty()
            || hostname.starts_with('-')
            || hostname.chars().any(char::is_whitespace)
        {
            return Err(unsupported("invalid SSH hostname"));
        }

        Ok(Some(Self {
            username: username.map(str::to_owned),
            hostname: hostname.to_owned(),
            port: port.map(str::to_owned),
            path,
            scp,
        }))
    }
}

struct Location<'a> {
    authority: &'a str,
    path: String,
    scp: bool,
}

impl<'a> Location<'a> {
    fn of(url: &'a str) -> Result<Option<Self>, TrunkError> {
        if let Some(address) = url.strip_prefix("ssh://") {
            let (authority, path) = address
                .split_once('/')
                .ok_or_else(|| unsupported("SSH URL has no repository path"))?;
            return Ok(Some(Self {
                authority,
                path: format!("/{path}"),
                scp: false,
            }));
        }

        let is_drive_letter = |separator: usize| cfg!(windows) && separator == 1;
        let separator = scp_separator(url)
            .filter(|separator| !url.contains("://") && !is_drive_letter(*separator));
        Ok(separator.map(|separator| Self {
            authority: &url[..separator],
            path: url[separator + 1..].to_owned(),
            scp: true,
        }))
    }
}

/// The colon that ends the host of `host:path`, which a slash before it turns into a path.
fn scp_separator(url: &str) -> Option<usize> {
    let mut brackets = 0;
    for (index, character) in url.char_indices() {
        match character {
            '[' => brackets += 1,
            ']' => brackets -= 1,
            ':' if brackets == 0 => return Some(index),
            '/' if brackets == 0 => return None,
            _ => {}
        }
    }
    None
}

fn split_port(host: &str) -> Result<(&str, Option<&str>), TrunkError> {
    if let Some(host) = host.strip_prefix('[') {
        let (hostname, suffix) = host
            .split_once(']')
            .ok_or_else(|| unsupported("invalid SSH host syntax"))?;
        return Ok((hostname, suffix.strip_prefix(':')));
    }

    Ok(host
        .rsplit_once(':')
        .map_or((host, None), |(hostname, port)| (hostname, Some(port))))
}

#[cfg(test)]
mod tests;
