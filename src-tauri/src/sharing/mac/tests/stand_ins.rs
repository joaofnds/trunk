use std::path::{Path, PathBuf};

use trunk_git::test_repo::write_program;

use super::answers::never;
use crate::sharing::mac::Mac;
use crate::sharing::mac::launchd::Launchd;

/// A Mac whose Tailscale client is the program at `tailscale`, with no deadline
/// that passes before a call is answered and a launchd that cannot be run, so no
/// test reaches this Mac's.
pub(super) fn with_tailscale(tailscale: &Path) -> Mac {
    let named = tailscale.display().to_string();
    Mac {
        answer_by: never,
        stop_by: never,
        launchd: Some(Launchd {
            program: "/nowhere/no-launchd".into(),
            ..Launchd::of_this_account()
        }),
        ..Mac::from_environment(|name| (name == "TRUNK_TAILSCALE").then(|| named.clone()))
    }
}

pub(super) fn stand_in(folder: &Path, said: &str, status: i32) -> PathBuf {
    program(
        folder.join("tailscale"),
        &format!("echo \"$*\" >> \"$(dirname \"$0\")/called\"\necho '{said}' >&2\nexit {status}"),
    )
}

pub(super) fn program(path: PathBuf, steps: &str) -> PathBuf {
    write_program(&path, &format!("#!/bin/sh\n{steps}\n"));

    path
}

pub(super) fn called(folder: &Path) -> Vec<String> {
    std::fs::read_to_string(folder.join("called"))
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}
