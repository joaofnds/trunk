use std::path::PathBuf;

use crate::tailscale::Tailscale;

pub(super) fn located(named: Option<&str>, installed: &[&str]) -> Option<PathBuf> {
    Tailscale::from_environment(
        |variable| {
            assert_eq!(variable, "TRUNK_TAILSCALE");
            named.map(str::to_owned)
        },
        |path| installed.iter().any(|at| std::path::Path::new(at) == path),
    )
    .map(|tailscale| tailscale.program)
}
