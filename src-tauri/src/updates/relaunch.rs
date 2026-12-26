use std::io;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Stdio};

use trunk_git::child;

use super::installation::mac_bundle;

/// The Dock gives a second icon to a copy opened while Launch Services still lists the old one,
/// and Trunk's single-instance check ends one opened while the old one still runs.
const ONCE_THE_OLD_COPY_IS_GONE: &str = r#"
old_copy=$0 lookup=$1 pause=$2 open=$3 lookups=$4 bundle=$5 program=$6
while kill -0 "$old_copy"; do "$pause" 0.05; done
while [ "$lookups" -gt 0 ] && [ -n "$("$lookup" find pid="$old_copy")" ]; do
    lookups=$((lookups - 1))
    "$pause" 0.05
done
"$open" -n "$bundle" || exec "$program"
"#;

pub(super) fn once_this_copy_quits() -> io::Result<()> {
    let program = tauri::utils::platform::current_exe()?;
    let relaunch = Relaunch {
        lookup: Path::new("/usr/bin/lsappinfo"),
        pause: Path::new("/bin/sleep"),
        open: Path::new("/usr/bin/open"),
        lookups: 200,
    };
    relaunch.after(std::process::id(), &program)?;

    Ok(())
}

struct Relaunch<'a> {
    lookup: &'a Path,
    pause: &'a Path,
    open: &'a Path,
    lookups: u32,
}

impl Relaunch<'_> {
    fn after(&self, old_copy: u32, program: &Path) -> io::Result<Child> {
        let bundle = mac_bundle(program).ok_or(io::ErrorKind::NotFound)?;

        child::command("/bin/sh")
            .args(["-c", ONCE_THE_OLD_COPY_IS_GONE])
            .arg(old_copy.to_string())
            .args([self.lookup, self.pause, self.open])
            .arg(self.lookups.to_string())
            .args([bundle, program])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
    }
}

#[cfg(test)]
mod tests;
