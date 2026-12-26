use trunk_update_release::{Package, Release, Target, stable_version};

use super::APPLE_SILICON;

const BYTES: &[u8] = include_bytes!("../fixtures/package.tar.gz");

pub(crate) fn release<'a>(version: &str, public_key: &'a str) -> Release<'a> {
    Release {
        version: stable_version(version).unwrap(),
        public_key,
        minimum_mac_os: "13.3",
    }
}

pub(crate) fn package(target: Target, signature: &str) -> Package {
    Package {
        target,
        bytes: BYTES.to_vec(),
        signature: signature.to_owned(),
    }
}

pub(crate) fn mac() -> Package {
    package(Target::MacAppleSilicon, APPLE_SILICON)
}
