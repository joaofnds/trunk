//! The records dscl prints for a Mac's accounts, for the tests that read them.

use super::Account;

/// A record as dscl prints it, with `authority` as its one authentication
/// authority, or none.
pub(super) fn record(name: &str, uid: &str, authority: Option<&str>) -> String {
    let authority = authority.map_or_else(String::new, |authority| {
            format!(
                "<key>dsAttrTypeStandard:AuthenticationAuthority</key><array><string>{authority}</string><string>;SecureToken;</string></array>"
            )
        });
    format!(
        "<dict>{authority}<key>dsAttrTypeStandard:RecordName</key><array><string>{name}</string></array><key>dsAttrTypeStandard:UniqueID</key><array><string>{uid}</string></array></dict>"
    )
}

pub(super) fn printed_records(records: &[String]) -> Vec<u8> {
    format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><array>{}</array></plist>",
            records.concat()
        )
        .into_bytes()
}

pub(super) const SHADOW_HASH: Option<&str> =
    Some(";ShadowHash;HASHLIST:&lt;SALTED-SHA512-PBKDF2,SRP-RFC5054-4096-SHA512-PBKDF2&gt;");

pub(super) fn this_macs() -> Vec<String> {
    vec![
        record("joaofnds", "501", SHADOW_HASH),
        record("_nixbld1", "351", None),
        record("nobody", "-2", None),
        record("root", "0", Some(";DisabledUser;")),
    ]
}

pub(super) fn named(accounts: &[Account]) -> Vec<&str> {
    accounts
        .iter()
        .map(|account| account.name.as_str())
        .collect()
}
