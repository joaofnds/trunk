use std::io;
use std::process::Stdio;

/// What macOS keeps its accounts in, which dscl reads.
const DSCL: &str = "/usr/bin/dscl";

const ACCOUNTS: [&str; 7] = [
    "-plist",
    ".",
    "-readall",
    "/Users",
    "UniqueID",
    "AuthenticationAuthority",
    "RecordName",
];

const SEARCH_PATHS: [&str; 6] = [
    "-plist",
    "/Search",
    "-read",
    "/",
    "SearchPath",
    "CSPSearchPath",
];

/// The records of every account on this Mac, as dscl prints them.
///
/// # Errors
///
/// Returns why in words a user is shown when dscl does not print them.
pub(super) async fn accounts() -> io::Result<Vec<u8>> {
    ask(&ACCOUNTS).await
}

/// The directory nodes this Mac signs accounts in from, as dscl prints them: the search
/// path in effect, and the custom one, which is in effect when its policy is chosen.
///
/// # Errors
///
/// Returns why in words a user is shown when dscl does not print them.
pub(super) async fn search_paths() -> io::Result<Vec<u8>> {
    ask(&SEARCH_PATHS).await
}

/// What dscl prints when asked `arguments`.
async fn ask(arguments: &[&str]) -> io::Result<Vec<u8>> {
    let output = tokio::process::Command::from(trunk_git::child::command(DSCL))
        .args(arguments)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output()
        .await
        .map_err(|error| io::Error::other(format!("macOS could not list its accounts: {error}")))?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "macOS could not list its accounts: dscl {}",
            output.status
        )));
    }

    Ok(output.stdout)
}
