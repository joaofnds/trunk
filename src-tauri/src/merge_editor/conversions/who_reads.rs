use super::CORE;

/// The environment variables git reads and libgit2 does not.
const READ_BY_GIT_ALONE: [&str; 7] = [
    "GIT_CONFIG",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_SYSTEM",
    "GIT_ATTR_SOURCE",
    "GIT_ATTR_NOSYSTEM",
    "GIT_ATTR_GLOBAL",
    "GIT_ATTR_SYSTEM",
];

/// The conditions of an `includeIf` that libgit2 follows.
const FOLLOWED_CONDITIONS: [&[u8]; 3] = [b"gitdir:", b"gitdir/i:", b"onbranch:"];

/// Whether libgit2 would read other conversion settings than the user's git does. It
/// looks global and system configuration up in its own way, and skips the `includeIf`
/// conditions it does not know.
#[expect(
    clippy::disallowed_methods,
    reason = "libgit2 and the git started here read these from the process, so nothing else can say what they see"
)]
pub(super) fn requires_user_git(config: &git2::Config) -> Result<bool, git2::Error> {
    if READ_BY_GIT_ALONE
        .iter()
        .any(|key| std::env::var_os(key).is_some())
        || std::env::var_os("GIT_CONFIG_COUNT").is_some_and(|n| n != "0")
        || std::env::var_os("GIT_CONFIG_GLOBAL").is_some_and(|p| p != "/dev/null")
    {
        return Ok(true);
    }

    let ignored = IgnoredByGit {
        global: std::env::var_os("GIT_CONFIG_GLOBAL").is_some(),
        system: std::env::var_os("GIT_CONFIG_NOSYSTEM").is_some(),
    };
    let mut entries = config.entries(None)?;
    while let Some(entry) = entries.next() {
        let entry = entry?;
        if is_skipped_include(entry.name_bytes())
            || (ignored.holds(entry.level()) && is_conversion_setting(entry.name_bytes()))
        {
            return Ok(true);
        }
    }

    Ok(false)
}

/// The configuration the environment tells git to leave out, which libgit2 reads.
struct IgnoredByGit {
    global: bool,
    system: bool,
}

impl IgnoredByGit {
    const fn holds(&self, level: git2::ConfigLevel) -> bool {
        match level {
            git2::ConfigLevel::Global | git2::ConfigLevel::XDG => self.global,
            git2::ConfigLevel::System | git2::ConfigLevel::ProgramData => self.system,
            _ => false,
        }
    }
}

fn is_skipped_include(key: &[u8]) -> bool {
    key.strip_prefix(b"includeif.").is_some_and(|condition| {
        !FOLLOWED_CONDITIONS
            .iter()
            .any(|followed| condition.starts_with(followed))
    })
}

fn is_conversion_setting(key: &[u8]) -> bool {
    key == b"core.attributesfile"
        || key.starts_with(b"filter.")
        || CORE.iter().any(|setting| setting.as_bytes() == key)
}
