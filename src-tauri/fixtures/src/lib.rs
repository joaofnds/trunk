#![expect(
    clippy::missing_panics_doc,
    reason = "every builder here panics on a git error, since a fixture that cannot be built is broken"
)]

use std::sync::Once;

use git2::ConfigLevel;

pub mod cases;
pub mod fingerprint;
pub mod one_pack;
pub mod repo;

static ISOLATED: Once = Once::new();

/// Keeps the operator's `~/.gitconfig` out of every fixture.
///
/// libgit2 ignores `GIT_CONFIG_GLOBAL`, so its search paths are blanked, and only before
/// the first `Repository` is opened on any thread, since a config file it has read stays
/// read.
pub fn isolate() {
    ISOLATED.call_once(|| {
        for level in [
            ConfigLevel::Global,
            ConfigLevel::XDG,
            ConfigLevel::System,
            ConfigLevel::ProgramData,
        ] {
            // SAFETY: libgit2's options are process-global and unsynchronised. This runs
            // once, before any other libgit2 use in the process, so nothing reads them
            // concurrently.
            unsafe { git2::opts::set_search_path(level, "") }
                .expect("blank libgit2's config search path");
        }
    });
}
