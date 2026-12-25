use std::io;
use std::process::Stdio;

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

pub(super) async fn accounts() -> io::Result<Vec<u8>> {
    ask(&ACCOUNTS).await
}

pub(super) async fn search_paths() -> io::Result<Vec<u8>> {
    ask(&SEARCH_PATHS).await
}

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
