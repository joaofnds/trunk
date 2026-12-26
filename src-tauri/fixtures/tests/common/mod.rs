#![allow(
    dead_code,
    reason = "each file in tests/ is a crate of its own, and uses some of these helpers"
)]

pub(crate) mod oracles;

use std::path::Path;
use std::process::{Command, Output};

use trunk_fixtures::cases::{CASES, Case};

pub(crate) fn case(name: &str) -> &'static Case {
    CASES
        .iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("{name} is not in CASES"))
}

pub(crate) fn loose_objects(repo: &Path) -> usize {
    std::fs::read_dir(repo.join(".git/objects"))
        .unwrap()
        .map(|dir| dir.unwrap())
        .filter(|dir| dir.file_name().len() == 2)
        .map(|dir| std::fs::read_dir(dir.path()).unwrap().count())
        .sum()
}

pub(crate) fn fixtures_command(args: &[&std::ffi::OsStr]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fixtures"));
    command.args(args);

    command
}

pub(crate) fn fixtures(args: &[&std::ffi::OsStr]) -> Output {
    fixtures_command(args).output().unwrap()
}

pub(crate) fn build(case: &str, out: &Path) -> Output {
    fixtures(&[
        "build".as_ref(),
        case.as_ref(),
        "--out".as_ref(),
        out.as_os_str(),
    ])
}
