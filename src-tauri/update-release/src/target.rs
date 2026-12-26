use semver::Version;
use serde::Deserialize;

use crate::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub enum Target {
    MacAppleSilicon,
    MacIntel,
    WindowsSetup,
    WindowsMsi,
    LinuxAppImage,
}

impl Target {
    const ALL: [Self; 5] = [
        Self::MacAppleSilicon,
        Self::MacIntel,
        Self::WindowsSetup,
        Self::WindowsMsi,
        Self::LinuxAppImage,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::MacAppleSilicon => "darwin-aarch64",
            Self::MacIntel => "darwin-x86_64",
            Self::WindowsSetup => "windows-x86_64-nsis",
            Self::WindowsMsi => "windows-x86_64-msi",
            Self::LinuxAppImage => "linux-x86_64-appimage",
        }
    }

    /// The release file this target updates from, under the name `tauri-action` gives it.
    #[must_use]
    pub fn package(self, version: &Version) -> String {
        let suffix = match self {
            Self::MacAppleSilicon => "aarch64.app.tar.gz",
            Self::MacIntel => "x64.app.tar.gz",
            Self::WindowsSetup => "x64-setup.exe",
            Self::WindowsMsi => "x64_en-US.msi",
            Self::LinuxAppImage => "amd64.AppImage",
        };

        format!("Trunk_{version}_{suffix}")
    }

    pub(crate) const fn is_mac(self) -> bool {
        matches!(self, Self::MacAppleSilicon | Self::MacIntel)
    }
}

impl TryFrom<String> for Target {
    type Error = Error;

    fn try_from(name: String) -> Result<Self, Error> {
        Self::ALL
            .into_iter()
            .find(|target| target.name() == name)
            .ok_or(Error::UnknownTarget(name))
    }
}
