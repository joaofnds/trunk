use minisign_verify::PublicKey;
use semver::Version;
use serde_json::{Map, Value, json};

use crate::signature::{decoded, decoded_signature, signed_for};
use crate::{Error, Target};

pub const MAX_PACKAGE_BYTES: usize = 128 * 1024 * 1024;

const DOWNLOADS: &str = "https://github.com/joaofnds/trunk/releases/download";

pub struct Release<'a> {
    pub version: Version,
    pub public_key: &'a str,
    pub minimum_mac_os: &'a str,
}

pub struct Package {
    pub target: Target,
    pub bytes: Vec<u8>,
    pub signature: String,
}

impl Release<'_> {
    /// # Errors
    /// Rejects a package the app that downloads it would refuse.
    pub fn feed(&self, packages: &[Package]) -> Result<Value, Error> {
        let key = decoded(self.public_key)
            .and_then(|text| PublicKey::decode(&text).ok())
            .ok_or(Error::PublicKey)?;

        let mut platforms = Map::new();
        for package in packages {
            self.verify(&key, package)?;
            platforms.insert(package.target.name().to_owned(), self.platform(package));
        }

        Ok(json!({"version": self.version.to_string(), "platforms": platforms}))
    }

    fn verify(&self, key: &PublicKey, package: &Package) -> Result<(), Error> {
        let target = package.target;
        if package.bytes.len() > MAX_PACKAGE_BYTES {
            return Err(Error::TooLarge(target));
        }

        let signature = decoded_signature(&package.signature).ok_or(Error::Signature(target))?;
        if key.verify(&package.bytes, &signature, false).is_err() {
            return Err(Error::Signature(target));
        }

        if !signed_for(&package.signature, target, &self.version) {
            return Err(Error::SignedForAnother(target));
        }

        Ok(())
    }

    fn platform(&self, package: &Package) -> Value {
        let file = package.target.package(&self.version);
        let mut platform = json!({
            "url": format!("{DOWNLOADS}/v{}/{file}", self.version),
            "signature": package.signature.trim(),
        });
        if package.target.is_mac() {
            platform["minimumOsVersion"] = self.minimum_mac_os.into();
        }

        platform
    }
}
