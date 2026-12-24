mod address;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;

use git2::Config;

use super::unsupported;
use crate::error::TrunkError;
pub(super) use address::SshAddress;

/// What `ssh -G` prints: each keyword in lower case, with every value it was given.
type SshConfiguration = BTreeMap<String, Vec<String>>;

/// The SSH configuration files `ssh -G` reads before it answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SshFiles {
    Users,
    Ignored,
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
    let effective = ssh_configuration(address, SshFiles::Users)?;
    let defaults = ssh_configuration(address, SshFiles::Ignored)?;
    let home =
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    ssh_settings(
        address,
        Answered {
            effective: &effective,
            defaults: &defaults,
        },
        home.as_deref(),
    )
}

/// What ssh answers for an address when it reads the user's files, and when it reads none.
#[derive(Clone, Copy)]
struct Answered<'a> {
    effective: &'a SshConfiguration,
    defaults: &'a SshConfiguration,
}

fn ssh_settings(
    address: &SshAddress,
    answered: Answered<'_>,
    home: Option<&Path>,
) -> Result<SshSettings, TrunkError> {
    let effective = answered.effective;
    refuse_other_routes(effective)?;
    refuse_other_policies(answered)?;
    refuse_more_known_hosts(effective, home)?;
    let identities = effective
        .get("identityfile")
        .into_iter()
        .flatten()
        .filter(|path| path.as_str() != "none")
        .map(|path| expand_home(path, home))
        .collect::<Result<Vec<_>, _>>()?;
    let identity_agent = first(effective, "identityagent");
    if identity_agent
        .is_some_and(|agent| !matches!(agent, "none" | "SSH_AUTH_SOCK" | "$SSH_AUTH_SOCK"))
    {
        return Err(unsupported(
            "a custom SSH IdentityAgent requires a manual fetch",
        ));
    }

    let username = first(effective, "user")
        .ok_or_else(|| unsupported("SSH configuration did not provide a username"))?;
    Ok(SshSettings {
        url: effective_url(address, effective, username)?,
        username: username.to_owned(),
        identities,
        use_agent: first(effective, "identitiesonly") != Some("yes")
            && identity_agent != Some("none"),
    })
}

fn first<'a>(configuration: &'a SshConfiguration, key: &str) -> Option<&'a str> {
    let values = configuration.get(key)?;
    values.first().map(String::as_str)
}

fn refuse_other_routes(effective: &SshConfiguration) -> Result<(), TrunkError> {
    let changed = [
        "proxycommand",
        "proxyjump",
        "hostkeyalias",
        "revokedhostkeys",
    ]
    .iter()
    .any(|key| first(effective, key).is_some_and(|value| value != "none"));
    if changed {
        return Err(unsupported(
            "SSH ProxyJump, ProxyCommand, host-key aliases, or revocation files require a manual fetch",
        ));
    }

    Ok(())
}

fn refuse_other_policies(
    Answered {
        effective,
        defaults,
    }: Answered<'_>,
) -> Result<(), TrunkError> {
    // System OpenSSH configuration can reorder the default preferences
    // without changing which algorithms it permits. Native libgit2
    // chooses its own supported preference order within that policy.
    let same_algorithms = [
        "ciphers",
        "macs",
        "kexalgorithms",
        "hostkeyalgorithms",
        "pubkeyacceptedalgorithms",
        "casignaturealgorithms",
    ]
    .iter()
    .all(|key| algorithm_set(effective, key) == algorithm_set(defaults, key));
    let same_trust = [
        "userknownhostsfile",
        "globalknownhostsfile",
        "verifyhostkeydns",
        "requiredrsasize",
        "canonicalizehostname",
    ]
    .iter()
    .all(|key| effective.get(*key) == defaults.get(*key));
    if !same_algorithms || !same_trust {
        return Err(unsupported(
            "custom SSH trust, algorithm, or hostname-canonicalization policy requires a manual fetch",
        ));
    }

    Ok(())
}

fn algorithm_set<'a>(configuration: &'a SshConfiguration, key: &str) -> Option<BTreeSet<&'a str>> {
    let values = configuration.get(key)?;
    Some(values.iter().flat_map(|value| value.split(',')).collect())
}

fn refuse_more_known_hosts(
    effective: &SshConfiguration,
    home: Option<&Path>,
) -> Result<(), TrunkError> {
    let read_by_libgit2 = home.map(|home| home.join(".ssh/known_hosts"));
    let files = ["globalknownhostsfile", "userknownhostsfile"]
        .iter()
        .filter_map(|key| first(effective, key))
        .flat_map(str::split_whitespace);
    for file in files {
        let path = expand_home(file, home)?;
        if Some(&path) != read_by_libgit2.as_ref() && path.is_file() {
            return Err(unsupported(
                "additional SSH known-host files require a manual fetch",
            ));
        }
    }

    Ok(())
}

fn effective_url(
    address: &SshAddress,
    effective: &SshConfiguration,
    username: &str,
) -> Result<String, TrunkError> {
    let hostname = first(effective, "hostname")
        .ok_or_else(|| unsupported("SSH configuration did not provide a hostname"))?;
    let port = first(effective, "port").unwrap_or("22");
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
    if address.scp {
        // libgit2 supports [host:port]:path, retaining scp's relative-path
        // semantics instead of turning it into an absolute ssh:// path.
        return Ok(format!("[{username}@{host}:{port}]:{}", address.path));
    }

    Ok(format!("ssh://{username}@{host}:{port}{}", address.path))
}

fn ssh_configuration(
    address: &SshAddress,
    files: SshFiles,
) -> Result<SshConfiguration, TrunkError> {
    let mut command = crate::child::command("ssh");
    command
        .args(["-G", "-oBatchMode=yes"])
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    if files == SshFiles::Ignored {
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
    let mut entries = SshConfiguration::new();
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
