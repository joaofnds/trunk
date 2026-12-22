use std::cell::Cell;
use std::path::PathBuf;

use git2::{Cred, CredentialType, RemoteCallbacks};

use super::ssh::SshSettings;

pub(super) fn credentials<'a>(
    ssh: Option<&'a SshSettings>,
    refused_http_auth: &'a Cell<bool>,
) -> RemoteCallbacks<'a> {
    let mut callbacks = RemoteCallbacks::new();
    let mut agent_attempted = false;
    let mut identity_index = 0;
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
        if allowed.contains(CredentialType::SSH_KEY) {
            if !agent_attempted && ssh.is_none_or(|ssh| ssh.use_agent) {
                agent_attempted = true;
                if let Ok(credential) = Cred::ssh_key_from_agent(username) {
                    return Ok(credential);
                }
            }
            if let Some(ssh) = ssh {
                while let Some(identity) = ssh.identities.get(identity_index) {
                    identity_index += 1;
                    if !identity.is_file() {
                        continue;
                    }
                    let mut public = identity.as_os_str().to_os_string();
                    public.push(".pub");
                    let public = PathBuf::from(public);
                    if let Ok(credential) = Cred::ssh_key(
                        username,
                        public.is_file().then_some(public.as_path()),
                        identity,
                        None,
                    ) {
                        return Ok(credential);
                    }
                }
            }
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
