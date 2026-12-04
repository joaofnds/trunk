//! The launch agent that keeps a sharing listener running with no Trunk window open,
//! and where a Trunk must be installed to share.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::app_identity::RELEASED;

/// The label launchd knows the listener's job by.
pub const LABEL: &str = "com.joaofnds.trunk.serve";

/// The loopback port the listener answers on, as a literal, so the port and the Serve
/// target are written from the one number.
macro_rules! listener_port {
    () => {
        47811
    };
}

/// The loopback port the listener answers on, which Serve forwards to. Distinct from
/// every port Serve itself listens on, so the two never collide.
pub const LISTENER_PORT: u16 = listener_port!();

/// Trunk's listener as Serve reaches it, which Turn On maps the sharing port to
/// behind a secret.
pub const TARGET: &str = concat!("http://127.0.0.1:", listener_port!());

/// Whether Serve's `target` is Trunk's listener, behind any secret or none.
#[must_use]
pub fn is_the_listener(target: &str) -> bool {
    target
        .strip_prefix(TARGET)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// How long launchd gives the listener to end its sessions once told to stop, after
/// which it kills it.
pub const TIME_TO_EXIT: Duration = Duration::from_secs(30);

/// How long a stop of the listener is waited on, a little longer than launchd
/// waits before it kills it.
pub const TIME_TO_STOP: Duration = TIME_TO_EXIT.saturating_add(Duration::from_secs(5));

/// Where the launch agent's plist lives under `home`.
#[must_use]
pub fn plist_path(home: &Path) -> PathBuf {
    home.join("Library/LaunchAgents")
        .join(format!("{LABEL}.plist"))
}

/// The plist that runs `program` as the listener, keeping its files and store in
/// `data`, the folder the Trunk that turned sharing on wrote its secret to.
///
/// launchd starts it each time it is loaded, at login among them, and again when it
/// exits with a failure, such as a crash, no more often than every ten seconds. A
/// listener that stops on purpose, told to or because the Mac may not share, exits
/// 0, and launchd leaves it stopped, so a reason that holds cannot loop.
///
/// # Panics
///
/// Never: a plist of strings, numbers and booleans always writes to memory.
#[must_use]
pub fn written(program: &Path, data: &Path) -> Vec<u8> {
    let mut agent = plist::Dictionary::new();
    agent.insert("Label".into(), LABEL.into());
    agent.insert(
        "ProgramArguments".into(),
        plist::Value::Array(vec![
            program.display().to_string().into(),
            "serve".into(),
            "--port".into(),
            LISTENER_PORT.to_string().into(),
        ]),
    );
    agent.insert("RunAtLoad".into(), true.into());
    let mut keep_alive = plist::Dictionary::new();
    keep_alive.insert("SuccessfulExit".into(), false.into());
    agent.insert("KeepAlive".into(), keep_alive.into());
    // With none, launchd throttles the job's CPU and I/O, and a viewer waits on
    // every command it runs.
    agent.insert("ProcessType".into(), "Interactive".into());
    agent.insert("ExitTimeOut".into(), TIME_TO_EXIT.as_secs().into());
    agent.insert(
        "AssociatedBundleIdentifiers".into(),
        plist::Value::Array(vec![RELEASED.into()]),
    );
    agent.insert("StandardOutPath".into(), "/dev/null".into());
    agent.insert("StandardErrorPath".into(), "/dev/null".into());
    let mut environment = plist::Dictionary::new();
    environment.insert("TRUNK_DATA_DIR".into(), data.display().to_string().into());
    agent.insert("EnvironmentVariables".into(), environment.into());

    let mut written = Vec::new();
    plist::Value::Dictionary(agent)
        .to_writer_xml(&mut written)
        .expect("a plist of strings, numbers and booleans writes to memory");
    written
}

/// The program the plist `written` runs, or `None` when it is no plist this module
/// writes.
#[must_use]
pub fn program_of(written: &[u8]) -> Option<PathBuf> {
    let agent: plist::Value = plist::from_bytes(written).ok()?;
    let arguments = agent.as_dictionary()?.get("ProgramArguments")?.as_array()?;

    Some(arguments.first()?.as_string()?.into())
}

/// Why the Trunk at `executable`, built under `identifier`, may not share.
///
/// Only the released Trunk installed in `/Applications`, or in `Applications` under
/// `home`, shares. A Trunk run from anywhere else, such as a disk image or a build
/// folder, would leave a launch agent naming a program that goes away.
///
/// # Errors
///
/// Returns why in words a user is shown.
pub fn installed(executable: &Path, home: &Path, identifier: &str) -> Result<(), String> {
    if identifier != RELEASED {
        return Err(format!(
            "this build of Trunk ({identifier}) is not the released one, which alone shares"
        ));
    }
    let bundle = executable.ancestors().find(|ancestor| {
        ancestor
            .extension()
            .is_some_and(|extension| extension == "app")
    });
    let in_applications = bundle.and_then(Path::parent).is_some_and(|folder| {
        folder == Path::new("/Applications") || folder == home.join("Applications")
    });
    if !in_applications {
        return Err("Trunk is not installed in Applications".to_owned());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const INSTALLED: &str = "/Applications/Trunk.app/Contents/MacOS/trunk";

    const STORE: &str = "/Users/ada/store";

    #[test]
    fn the_plist_runs_the_listener_on_its_port_and_again_only_when_it_fails_reading_the_guis_data_folder()
     {
        let expected = plist::Value::from_reader_xml(
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
  <key>Label</key><string>com.joaofnds.trunk.serve</string>
  <key>ProgramArguments</key>
  <array><string>{INSTALLED}</string><string>serve</string><string>--port</string><string>47811</string></array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>
  <key>ProcessType</key><string>Interactive</string>
  <key>ExitTimeOut</key><integer>30</integer>
  <key>AssociatedBundleIdentifiers</key><array><string>com.joaofnds.trunk</string></array>
  <key>StandardOutPath</key><string>/dev/null</string>
  <key>StandardErrorPath</key><string>/dev/null</string>
  <key>EnvironmentVariables</key><dict><key>TRUNK_DATA_DIR</key><string>/Users/ada/store</string></dict>
</dict></plist>"#
            )
            .as_bytes(),
        )
        .unwrap();

        let agent: plist::Value =
            plist::from_bytes(&written(Path::new(INSTALLED), Path::new(STORE))).unwrap();

        assert_eq!(agent, expected);
    }

    #[test]
    fn the_program_a_plist_runs_reads_back() {
        assert_eq!(
            program_of(&written(Path::new(INSTALLED), Path::new(STORE))),
            Some(PathBuf::from(INSTALLED))
        );
        assert_eq!(program_of(b"not a plist"), None);
    }

    #[test]
    fn the_plist_lives_among_the_accounts_launch_agents() {
        assert_eq!(
            plist_path(Path::new("/Users/ada")),
            Path::new("/Users/ada/Library/LaunchAgents/com.joaofnds.trunk.serve.plist")
        );
    }

    #[test]
    fn the_released_trunk_in_either_applications_folder_shares() {
        let home = Path::new("/Users/ada");

        assert_eq!(installed(Path::new(INSTALLED), home, RELEASED), Ok(()));
        assert_eq!(
            installed(
                Path::new("/Users/ada/Applications/Trunk.app/Contents/MacOS/trunk"),
                home,
                RELEASED
            ),
            Ok(())
        );
    }

    /// Whether the released Trunk at `executable` is refused for where it runs from.
    fn refused_where_it_runs(executable: &str) -> bool {
        installed(Path::new(executable), Path::new("/Users/ada"), RELEASED)
            == Err("Trunk is not installed in Applications".to_owned())
    }

    #[test]
    fn a_trunk_run_from_a_disk_image_does_not_share() {
        assert!(refused_where_it_runs(
            "/Volumes/Trunk/Trunk.app/Contents/MacOS/trunk"
        ));
    }

    #[test]
    fn a_trunk_run_from_downloads_does_not_share() {
        assert!(refused_where_it_runs(
            "/Users/ada/Downloads/Trunk.app/Contents/MacOS/trunk"
        ));
    }

    #[test]
    fn a_trunk_in_a_folder_inside_applications_does_not_share() {
        assert!(refused_where_it_runs(
            "/Applications/Tools/Trunk.app/Contents/MacOS/trunk"
        ));
    }

    #[test]
    fn a_trunk_built_in_a_checkout_does_not_share() {
        assert!(refused_where_it_runs(
            "/Users/ada/code/trunk/src-tauri/target/debug/trunk"
        ));
    }

    #[test]
    fn a_build_under_another_identifier_does_not_share() {
        let refused = installed(
            Path::new(INSTALLED),
            Path::new("/Users/ada"),
            "com.joaofnds.trunk.dev",
        );

        assert!(refused.unwrap_err().contains("com.joaofnds.trunk.dev"));
    }
}
