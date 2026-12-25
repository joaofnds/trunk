use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::{mem, slice};

use git2::{Cred, CredentialType, RemoteCallbacks};

use super::ssh::SshSettings;

pub(super) fn credentials<'a>(
    ssh: Option<&'a SshSettings>,
    refused_http_auth: &'a Cell<bool>,
) -> RemoteCallbacks<'a> {
    let mut callbacks = RemoteCallbacks::new();
    let mut keys = SshKeys::of(ssh);
    callbacks.credentials(move |url, username, allowed| {
        if url.starts_with("http://") || url.starts_with("https://") {
            refused_http_auth.set(true);
            return Err(credential_input_error());
        }

        validate_credential_input(url, username)?;

        let username = ssh.map_or_else(|| username.unwrap_or("git"), |ssh| ssh.username.as_str());
        if allowed.contains(CredentialType::USERNAME) {
            return Cred::username(username);
        }

        if allowed.contains(CredentialType::SSH_KEY)
            && let Some(key) = keys.offer(username)
        {
            return Ok(key);
        }

        if allowed.contains(CredentialType::DEFAULT) {
            return Cred::default();
        }

        Err(git2::Error::new(
            git2::ErrorCode::Auth,
            git2::ErrorClass::Ssh,
            "no noninteractive credentials available",
        ))
    });
    callbacks
}

/// The keys one connection has yet to offer. libgit2 asks again for each key the server
/// refuses, so a key offered twice would keep it asking.
struct SshKeys<'a> {
    agent: bool,
    identities: slice::Iter<'a, PathBuf>,
}

impl<'a> SshKeys<'a> {
    fn of(ssh: Option<&'a SshSettings>) -> Self {
        Self {
            agent: ssh.is_none_or(|ssh| ssh.use_agent),
            identities: ssh.map_or_else(|| [].iter(), |ssh| ssh.identities.iter()),
        }
    }

    fn offer(&mut self, username: &str) -> Option<Cred> {
        if mem::take(&mut self.agent)
            && let Ok(key) = Cred::ssh_key_from_agent(username)
        {
            return Some(key);
        }

        self.identities
            .by_ref()
            .filter(|identity| identity.is_file())
            .find_map(|identity| key_in(identity, username))
    }
}

fn key_in(identity: &Path, username: &str) -> Option<Cred> {
    let public = identity.with_added_extension("pub");
    let public = public.is_file().then_some(public.as_path());
    Cred::ssh_key(username, public, identity, None).ok()
}

fn credential_input_error() -> git2::Error {
    git2::Error::new(
        git2::ErrorCode::Auth,
        git2::ErrorClass::Http,
        "noninteractive credential data was unavailable or unsafe",
    )
}

fn validate_credential_input(url: &str, username: Option<&str>) -> Result<(), git2::Error> {
    let control = |byte: u8| matches!(byte, 0 | b'\r' | b'\n');
    // The native URL parser decodes user and host fields before invoking us.
    if url.bytes().any(control)
        || username.is_some_and(|username| username.bytes().any(control))
        || url.as_bytes().windows(3).any(|bytes| {
            bytes[0] == b'%'
                && bytes[1] == b'0'
                && matches!(bytes[2], b'0' | b'a' | b'A' | b'd' | b'D')
        })
    {
        return Err(credential_input_error());
    }

    Ok(())
}

#[cfg(test)]
mod tests;
