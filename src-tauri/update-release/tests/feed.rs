use serde_json::json;
use trunk_update_release::{Error, MAX_PACKAGE_BYTES, Package, Release, Target, stable_version};

const KEY: &str = include_str!("fixtures/public-key.txt");
const OTHER_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEE0OUVGNDc0NkZBNkU2RDcKUldUWDVxWnZkUFNlcERHV2cyYno4bjZBclFuQk13Z1FLMWdlVm9zb3JjYkx6Y3VuRCtLSitjWWU=";
const APPLE_SILICON: &str = include_str!("fixtures/apple-silicon.sig");
const APPIMAGE: &str = include_str!("fixtures/appimage.sig");
const BYTES: &[u8] = include_bytes!("fixtures/package.tar.gz");

fn release<'a>(version: &str, public_key: &'a str) -> Release<'a> {
    Release {
        version: stable_version(version).unwrap(),
        public_key,
        minimum_mac_os: "13.3",
    }
}

fn package(target: Target, signature: &str) -> Package {
    Package {
        target,
        bytes: BYTES.to_vec(),
        signature: signature.to_owned(),
    }
}

fn mac() -> Package {
    package(Target::MacAppleSilicon, APPLE_SILICON)
}

#[test]
fn a_feed_names_each_package_with_its_signature() {
    let feed = release("2.0.0", KEY).feed(&[mac(), package(Target::LinuxAppImage, APPIMAGE)]);

    assert_eq!(
        feed,
        Ok(json!({"version": "2.0.0", "platforms": {
            "darwin-aarch64": {
                "url": "https://github.com/joaofnds/trunk/releases/download/v2.0.0/Trunk_2.0.0_aarch64.app.tar.gz",
                "signature": APPLE_SILICON.trim(),
                "minimumOsVersion": "13.3",
            },
            "linux-x86_64-appimage": {
                "url": "https://github.com/joaofnds/trunk/releases/download/v2.0.0/Trunk_2.0.0_amd64.AppImage",
                "signature": APPIMAGE.trim(),
            },
        }}))
    );
}

#[test]
fn a_package_signed_for_another_version_is_refused() {
    let feed = release("2.0.1", KEY).feed(&[mac()]);

    assert_eq!(feed, Err(Error::SignedForAnother(Target::MacAppleSilicon)));
}

#[test]
fn a_package_signed_for_another_target_is_refused() {
    let feed = release("2.0.0", KEY).feed(&[package(Target::MacIntel, APPLE_SILICON)]);

    assert_eq!(feed, Err(Error::SignedForAnother(Target::MacIntel)));
}

#[test]
fn a_package_signed_with_another_key_is_refused() {
    let feed = release("2.0.0", OTHER_KEY).feed(&[mac()]);

    assert_eq!(feed, Err(Error::Signature(Target::MacAppleSilicon)));
}

#[test]
fn a_package_changed_after_signing_is_refused() {
    let mut changed = mac();
    changed.bytes[100] ^= 1;

    let feed = release("2.0.0", KEY).feed(&[changed]);

    assert_eq!(feed, Err(Error::Signature(Target::MacAppleSilicon)));
}

#[test]
fn a_package_larger_than_the_app_downloads_is_refused() {
    let mut oversized = mac();
    oversized
        .bytes
        .resize(usize::try_from(MAX_PACKAGE_BYTES).unwrap() + 1, 0);

    let feed = release("2.0.0", KEY).feed(&[oversized]);

    assert_eq!(feed, Err(Error::TooLarge(Target::MacAppleSilicon)));
}

#[test]
fn an_unset_public_key_is_refused() {
    let feed = release("2.0.0", "").feed(&[mac()]);

    assert_eq!(feed, Err(Error::PublicKey));
}
