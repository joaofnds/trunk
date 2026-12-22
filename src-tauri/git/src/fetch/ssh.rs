use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;

use git2::Config;

use super::unsupported;
use crate::error::TrunkError;

#[derive(Debug)]
pub(super) struct SshAddress {
    username: Option<String>,
    hostname: String,
    port: Option<String>,
    path: String,
    scp: bool,
}

impl SshAddress {
    #[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
    pub(super) fn parse(url: &str) -> Result<Option<Self>, TrunkError> {
        let (authority, path, scp) = if let Some(address) = url.strip_prefix("ssh://") {
            let (authority, path) = address
                .split_once('/')
                .ok_or_else(|| unsupported("SSH URL has no repository path"))?;
            (authority, format!("/{path}"), false)
        } else if url.contains("://")
            || url.starts_with('/')
            || url.starts_with("./")
            || url.starts_with("../")
        {
            return Ok(None);
        } else {
            let mut brackets = 0;
            let separator = url.char_indices().find_map(|(index, character)| {
                match character {
                    '[' => brackets += 1,
                    ']' => brackets -= 1,
                    ':' if brackets == 0 => return Some(index),
                    '/' if brackets == 0 => return Some(usize::MAX),
                    _ => {}
                }
                None
            });
            let Some(separator) = separator.filter(|index| *index != usize::MAX) else {
                return Ok(None);
            };
            if cfg!(windows) && separator == 1 {
                return Ok(None);
            }
            (&url[..separator], url[separator + 1..].into(), true)
        };
        let (username, host) = match authority.rsplit_once('@') {
            Some((username, host)) => (Some(username.to_owned()), host),
            None => (None, authority),
        };
        if username
            .as_ref()
            .is_some_and(|username| username.contains(':') || username.contains('%'))
        {
            return Err(unsupported(
                "SSH URLs with embedded passwords or escaped usernames require a manual fetch",
            ));
        }
        let (hostname, port) = if let Some(host) = host.strip_prefix('[') {
            let (hostname, suffix) = host
                .split_once(']')
                .ok_or_else(|| unsupported("invalid SSH host syntax"))?;
            (
                hostname.to_owned(),
                suffix.strip_prefix(':').map(str::to_owned),
            )
        } else if let Some((hostname, port)) = host.rsplit_once(':') {
            (hostname.to_owned(), Some(port.to_owned()))
        } else {
            (host.to_owned(), None)
        };
        if hostname.is_empty()
            || hostname.starts_with('-')
            || hostname.chars().any(char::is_whitespace)
        {
            return Err(unsupported("invalid SSH hostname"));
        }
        Ok(Some(Self {
            username,
            hostname,
            port,
            path,
            scp,
        }))
    }
}

#[derive(Debug)]
pub(super) struct SshSettings {
    pub(super) url: String,
    pub(super) username: String,
    pub(super) identities: Vec<PathBuf>,
    pub(super) use_agent: bool,
}

#[expect(
    clippy::disallowed_methods,
    reason = "the ssh started here reads these from the process, so nothing else can say what it sees"
)]
pub(super) fn resolve_ssh(
    config: &Config,
    address: &SshAddress,
) -> Result<SshSettings, TrunkError> {
    if config.get_str("core.sshCommand").is_ok()
        || config.get_str("ssh.variant").is_ok()
        || ["GIT_SSH", "GIT_SSH_COMMAND"]
            .iter()
            .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()))
    {
        return Err(unsupported("custom SSH commands require a manual fetch"));
    }
    let effective = ssh_configuration(address, false)?;
    let defaults = ssh_configuration(address, true)?;
    let home =
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    ssh_settings(address, &effective, &defaults, home.as_deref())
}

#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
fn ssh_settings(
    address: &SshAddress,
    effective: &BTreeMap<String, Vec<String>>,
    defaults: &BTreeMap<String, Vec<String>>,
    home: Option<&Path>,
) -> Result<SshSettings, TrunkError> {
    let get = |key: &str| {
        effective
            .get(key)
            .and_then(|values| values.first())
            .map(String::as_str)
    };
    if [
        "proxycommand",
        "proxyjump",
        "hostkeyalias",
        "revokedhostkeys",
    ]
    .iter()
    .any(|key| get(key).is_some_and(|value| value != "none"))
    {
        return Err(unsupported(
            "SSH ProxyJump, ProxyCommand, host-key aliases, or revocation files require a manual fetch",
        ));
    }
    for key in [
        "ciphers",
        "macs",
        "kexalgorithms",
        "hostkeyalgorithms",
        "pubkeyacceptedalgorithms",
        "casignaturealgorithms",
        "userknownhostsfile",
        "globalknownhostsfile",
        "verifyhostkeydns",
        "requiredrsasize",
        "canonicalizehostname",
    ] {
        let compatible = if matches!(
            key,
            "ciphers"
                | "macs"
                | "kexalgorithms"
                | "hostkeyalgorithms"
                | "pubkeyacceptedalgorithms"
                | "casignaturealgorithms"
        ) {
            // System OpenSSH configuration can reorder the default preferences
            // without changing which algorithms it permits. Native libgit2
            // chooses its own supported preference order within that policy.
            effective.get(key).map(|values| algorithm_set(values))
                == defaults.get(key).map(|values| algorithm_set(values))
        } else {
            effective.get(key) == defaults.get(key)
        };
        if !compatible {
            return Err(unsupported(
                "custom SSH trust, algorithm, or hostname-canonicalization policy requires a manual fetch",
            ));
        }
    }
    for key in ["globalknownhostsfile", "userknownhostsfile"] {
        if let Some(files) = get(key) {
            for file in files.split_whitespace() {
                let path = expand_home(file, home)?;
                let primary = home.map(|home| home.join(".ssh/known_hosts"));
                if Some(&path) != primary.as_ref() && path.is_file() {
                    return Err(unsupported(
                        "additional SSH known-host files require a manual fetch",
                    ));
                }
            }
        }
    }
    let identities = effective
        .get("identityfile")
        .into_iter()
        .flatten()
        .filter(|path| path.as_str() != "none")
        .map(|path| expand_home(path, home))
        .collect::<Result<Vec<_>, _>>()?;
    let identity_agent = get("identityagent");
    if identity_agent
        .is_some_and(|agent| !matches!(agent, "none" | "SSH_AUTH_SOCK" | "$SSH_AUTH_SOCK"))
    {
        return Err(unsupported(
            "a custom SSH IdentityAgent requires a manual fetch",
        ));
    }
    let username = get("user")
        .ok_or_else(|| unsupported("SSH configuration did not provide a username"))?
        .to_owned();
    let hostname = get("hostname")
        .ok_or_else(|| unsupported("SSH configuration did not provide a hostname"))?;
    let port = get("port").unwrap_or("22");
    if port.parse::<u16>().ok().is_none_or(|port| port == 0)
        || hostname.starts_with('-')
        || hostname.chars().any(char::is_whitespace)
    {
        return Err(unsupported("invalid effective SSH address"));
    }
    let host = if hostname.contains(':') {
        format!("[{hostname}]")
    } else {
        hostname.into()
    };
    let url = if address.scp {
        // libgit2 supports [host:port]:path, retaining scp's relative-path
        // semantics instead of turning it into an absolute ssh:// path.
        format!("[{username}@{host}:{port}]:{}", address.path)
    } else {
        format!("ssh://{username}@{host}:{port}{}", address.path)
    };
    Ok(SshSettings {
        url,
        username,
        identities,
        use_agent: get("identitiesonly") != Some("yes") && identity_agent != Some("none"),
    })
}

fn algorithm_set(values: &[String]) -> BTreeSet<&str> {
    values.iter().flat_map(|value| value.split(',')).collect()
}

fn ssh_configuration(
    address: &SshAddress,
    defaults: bool,
) -> Result<BTreeMap<String, Vec<String>>, TrunkError> {
    let mut command = crate::child::command("ssh");
    command
        .args(["-G", "-oBatchMode=yes"])
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    if defaults {
        command.args(["-F", "none"]);
    }
    if let Some(username) = &address.username {
        command.arg("-l").arg(username);
    }
    if let Some(port) = &address.port {
        command.arg("-p").arg(port);
    }
    command.arg("--").arg(&address.hostname);
    let output = command.output().map_err(|_| {
        unsupported("OpenSSH is required to resolve this remote's SSH configuration")
    })?;
    if !output.status.success() {
        return Err(unsupported(
            "OpenSSH could not resolve this remote's SSH configuration",
        ));
    }
    let output = String::from_utf8(output.stdout)
        .map_err(|_| unsupported("SSH configuration is not UTF-8"))?;
    let mut entries = BTreeMap::<String, Vec<String>>::new();
    for line in output.lines() {
        if let Some((name, value)) = line.split_once(' ') {
            entries
                .entry(name.to_ascii_lowercase())
                .or_default()
                .push(value.to_owned());
        }
    }
    Ok(entries)
}

fn expand_home(path: &str, home: Option<&Path>) -> Result<PathBuf, TrunkError> {
    if let Some(path) = path.strip_prefix("~/") {
        return home
            .map(|home| home.join(path))
            .ok_or_else(|| unsupported("home directory is unavailable for SSH configuration"));
    }
    if path.contains('%') || path.starts_with('~') || path.starts_with('$') {
        return Err(unsupported(
            "unresolved SSH IdentityFile expansion requires a manual fetch",
        ));
    }
    Ok(path.into())
}

#[cfg(test)]
mod tests;
