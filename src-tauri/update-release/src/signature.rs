use base64::{Engine, engine::general_purpose::STANDARD};
use minisign_verify::Signature;
use semver::Version;

use crate::Target;

/// Whether `signature` was made for `target`'s package of `version`, by the file name and the
/// version the signer writes into it. Only a verified signature says this truthfully.
#[must_use]
pub fn signed_for(signature: &str, target: Target, version: &Version) -> bool {
    let Some(signature) = decoded_signature(signature) else {
        return false;
    };

    [
        format!("file:{}", target.package(version)),
        format!("version:{version}"),
    ]
    .iter()
    .all(|made_for| {
        signature
            .trusted_comment()
            .split('\t')
            .any(|part| part == made_for)
    })
}

pub(crate) fn decoded_signature(base64: &str) -> Option<Signature> {
    decoded(base64).and_then(|text| Signature::decode(&text).ok())
}

pub(crate) fn decoded(base64: &str) -> Option<String> {
    let bytes = STANDARD.decode(base64.trim()).ok()?;

    String::from_utf8(bytes).ok()
}
