use std::io;

use super::Account;

/// The lowest UID macOS gives an account a person signs in to.
const FIRST_PERSONS_UID: i64 = 500;

/// An account that has a password to sign in with carries this whatever its UID, so a
/// person's account hidden below 500 counts.
const SIGNS_IN_WITH_A_PASSWORD: &str = ";ShadowHash;";

const GUEST: &str = "Guest";

pub(super) fn counted(records: &[u8]) -> io::Result<Vec<Account>> {
    let records: Vec<Record> = plist::from_bytes(records)
        .map_err(|error| io::Error::other(format!("dscl printed no list of accounts: {error}")))?;

    let mut counted: Vec<Account> = Vec::new();
    for record in records {
        let Some((name, uid)) = record.account() else {
            continue;
        };

        if !record.counts(uid) || counted.iter().any(|known| known.uid == Some(uid)) {
            continue;
        }

        counted.push(Account {
            name,
            uid: Some(uid),
        });
    }

    Ok(counted)
}

pub(super) fn with_the_guest(mut accounts: Vec<Account>) -> Vec<Account> {
    if !accounts.iter().any(|account| account.name == GUEST) {
        accounts.push(Account {
            name: GUEST.to_owned(),
            uid: None,
        });
    }

    accounts
}

#[derive(serde::Deserialize)]
struct Record {
    #[serde(rename = "dsAttrTypeStandard:RecordName", default)]
    names: Vec<String>,
    #[serde(rename = "dsAttrTypeStandard:UniqueID", default)]
    uids: Vec<String>,
    #[serde(rename = "dsAttrTypeStandard:AuthenticationAuthority", default)]
    authorities: Vec<String>,
}

impl Record {
    fn account(&self) -> Option<(String, i64)> {
        Some((
            self.names.first()?.clone(),
            self.uids.first()?.parse().ok()?,
        ))
    }

    fn counts(&self, uid: i64) -> bool {
        uid >= FIRST_PERSONS_UID
            || self
                .authorities
                .iter()
                .any(|authority| authority.starts_with(SIGNS_IN_WITH_A_PASSWORD))
    }
}

#[cfg(test)]
mod tests;
