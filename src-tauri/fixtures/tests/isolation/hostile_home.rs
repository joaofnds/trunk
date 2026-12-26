use std::ffi::OsStr;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use super::CASES_UNDER_TEST;
use super::common::fixtures_command;

/// A HOME carrying the settings the shell corpus's isolation suite guarded against. Two of
/// them reach libgit2 and would move the corpus: `core.excludesFile` in `.gitconfig`,
/// hiding the file kitchen-sink stashes with -u, and `init.defaultBranch` in the XDG file,
/// which would name the HEAD of every bare remote 04 creates without one. The hook, the
/// signing and the identity never reach libgit2 (it runs no hooks, signs nothing, and every
/// fixture sets its own identity); they stay so the file reads as the whole hostile config.
pub(crate) fn hostile_home(home: &Path) {
    std::fs::write(home.join("ignore"), "src/wip3.ts\n").unwrap();
    let hooks = home.join("hooks");
    std::fs::create_dir(&hooks).unwrap();
    let hook = hooks.join("pre-commit");
    std::fs::write(
        &hook,
        "#!/bin/sh\necho hooked > hooked.txt\ngit add hooked.txt\n",
    )
    .unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(
        home.join(".gitconfig"),
        format!(
            "[core]\n\texcludesFile = {}\n\thooksPath = {}\n[commit]\n\tgpgsign = true\n[user]\n\tname = Hostile Operator\n\temail = hostile@example.invalid\n",
            home.join("ignore").display(),
            hooks.display()
        ),
    )
    .unwrap();
    let xdg = home.join(".config/git");
    std::fs::create_dir_all(&xdg).unwrap();
    std::fs::write(xdg.join("config"), "[init]\n\tdefaultBranch = trunk\n").unwrap();
}

pub(crate) fn build_under(home: &Path, out: &Path) {
    let mut args: Vec<&OsStr> = vec![OsStr::new("build")];
    args.extend(CASES_UNDER_TEST.iter().map(OsStr::new));
    args.push(OsStr::new("--out"));
    args.push(out.as_os_str());

    let output = fixtures_command(&args)
        .env("HOME", home)
        .env_remove("XDG_CONFIG_HOME")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "the build under HOME={} failed:\n{}",
        home.display(),
        String::from_utf8_lossy(&output.stderr)
    );
}
