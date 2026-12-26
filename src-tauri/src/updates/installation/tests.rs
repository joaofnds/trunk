use super::*;

#[test]
fn a_direct_mac_bundle_has_the_required_executable_layout() {
    assert_eq!(
        mac_bundle(Path::new("/Applications/Trunk.app/Contents/MacOS/trunk")),
        Some(Path::new("/Applications/Trunk.app"))
    );
}

#[test]
fn an_unbundled_executable_is_ineligible() {
    assert_eq!(mac_bundle(Path::new("/usr/local/bin/trunk")), None);
}

#[test]
fn a_mounted_installer_is_ineligible() {
    assert_eq!(
        mac_bundle(Path::new("/Volumes/Trunk/Trunk.app/Contents/MacOS/trunk")),
        None
    );
}

#[test]
fn a_translocated_bundle_is_ineligible() {
    assert_eq!(
        mac_bundle(Path::new(
            "/private/var/folders/x/AppTranslocation/id/Trunk.app/Contents/MacOS/trunk"
        )),
        None
    );
}

#[test]
fn a_copy_inside_homebrews_own_folder_is_ineligible() {
    assert_eq!(
        mac_bundle(Path::new(
            "/opt/homebrew/Caskroom/trunk/1.0/Trunk.app/Contents/MacOS/trunk"
        )),
        None
    );
}

#[test]
fn a_nix_darwin_copy_is_ineligible() {
    assert_eq!(
        mac_bundle(Path::new(
            "/Applications/Nix Apps/Trunk.app/Contents/MacOS/trunk"
        )),
        None
    );
}

#[test]
fn a_home_manager_copy_is_ineligible() {
    assert_eq!(
        mac_bundle(Path::new(
            "/Users/someone/Applications/Home Manager Apps/Trunk.app/Contents/MacOS/trunk"
        )),
        None
    );
}

#[test]
fn a_managed_linux_executable_is_ineligible() {
    assert!(blocked_path(Path::new("/nix/store/package/bin/trunk")));
}

#[test]
fn an_app_image_of_another_program_is_never_the_one_to_replace() {
    let dir = tempfile::TempDir::new().unwrap();
    let terminal = dir.path().join("Terminal.AppImage");
    std::fs::write(&terminal, "").unwrap();
    let environment = Environment::from_iter([
        ("APPIMAGE", terminal.as_os_str()),
        ("APPDIR", "/tmp/.mount_TerminalABC".as_ref()),
    ]);

    let replaced = app_image(&environment, Path::new("/opt/trunk/usr/bin/trunk"));

    assert_eq!(replaced, None);
}

mod the_target_of {
    use super::*;

    #[test]
    fn an_apple_silicon_app() {
        let build = Build {
            system: "macos",
            processor: "aarch64",
            bundle: BundleType::App,
        };

        assert_eq!(build.target(), Some(Target::MacAppleSilicon));
    }

    #[test]
    fn an_intel_mac_app() {
        let build = Build {
            system: "macos",
            processor: "x86_64",
            bundle: BundleType::App,
        };

        assert_eq!(build.target(), Some(Target::MacIntel));
    }

    #[test]
    fn a_windows_setup_program() {
        let build = Build {
            system: "windows",
            processor: "x86_64",
            bundle: BundleType::Nsis,
        };

        assert_eq!(build.target(), Some(Target::WindowsSetup));
    }

    #[test]
    fn a_windows_installer_package() {
        let build = Build {
            system: "windows",
            processor: "x86_64",
            bundle: BundleType::Msi,
        };

        assert_eq!(build.target(), Some(Target::WindowsMsi));
    }

    #[test]
    fn an_app_image() {
        let build = Build {
            system: "linux",
            processor: "x86_64",
            bundle: BundleType::AppImage,
        };

        assert_eq!(build.target(), Some(Target::LinuxAppImage));
    }

    #[test]
    fn an_arm_app_image_is_none() {
        let build = Build {
            system: "linux",
            processor: "aarch64",
            bundle: BundleType::AppImage,
        };

        assert_eq!(build.target(), None);
    }

    #[test]
    fn a_debian_package_is_none() {
        let build = Build {
            system: "linux",
            processor: "x86_64",
            bundle: BundleType::Deb,
        };

        assert_eq!(build.target(), None);
    }

    #[test]
    fn an_arm_windows_setup_program_is_none() {
        let build = Build {
            system: "windows",
            processor: "aarch64",
            bundle: BundleType::Nsis,
        };

        assert_eq!(build.target(), None);
    }
}

#[test]
fn a_development_executable_is_ineligible() {
    assert_eq!(target(&Environment::default()), None);
}
