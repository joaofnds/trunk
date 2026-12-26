use std::env;
use std::fs;
use std::path::Path;

use semver::Version;
use serde::Deserialize;
use trunk_update_release::{Package, Release, Target, stable_version};

type Failure = Box<dyn std::error::Error>;

const USAGE: &str = "usage: trunk-update-release packages TARGETS VERSION | \
    feed TARGETS TAURI_CONFIG VERSION PACKAGE_DIRECTORY";

#[derive(Deserialize)]
struct Config {
    bundle: Bundle,
    plugins: Plugins,
}

#[derive(Deserialize)]
struct Bundle {
    #[serde(rename = "macOS")]
    mac: MacBundle,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MacBundle {
    minimum_system_version: String,
}

#[derive(Deserialize)]
struct Plugins {
    updater: Updater,
}

#[derive(Deserialize)]
struct Updater {
    pubkey: String,
}

fn main() {
    if let Err(error) = run(&env::args().skip(1).collect::<Vec<_>>()) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn run(args: &[String]) -> Result<(), Failure> {
    match args {
        [command, targets, version] if command == "packages" => {
            let version = stable_version(version)?;
            for target in read_targets(targets)? {
                println!("{}", target.package(&version));
            }
        }
        [command, targets, config, version, directory] if command == "feed" => {
            let version = stable_version(version)?;
            let config: Config = serde_json::from_slice(&read(Path::new(config))?)?;
            let packages = read_targets(targets)?
                .into_iter()
                .map(|target| read_package(target, &version, Path::new(directory)))
                .collect::<Result<Vec<_>, _>>()?;
            let release = Release {
                version,
                public_key: &config.plugins.updater.pubkey,
                minimum_mac_os: &config.bundle.mac.minimum_system_version,
            };
            println!("{:#}", release.feed(&packages)?);
        }
        _ => return Err(USAGE.into()),
    }

    Ok(())
}

fn read_targets(path: &str) -> Result<Vec<Target>, Failure> {
    Ok(serde_json::from_slice(&read(Path::new(path))?)?)
}

fn read_package(target: Target, version: &Version, directory: &Path) -> Result<Package, Failure> {
    let file = directory.join(target.package(version));

    Ok(Package {
        target,
        signature: String::from_utf8(read(&file.with_added_extension("sig"))?)?,
        bytes: read(&file)?,
    })
}

fn read(path: &Path) -> Result<Vec<u8>, Failure> {
    fs::read(path).map_err(|error| format!("{}: {error}", path.display()).into())
}
