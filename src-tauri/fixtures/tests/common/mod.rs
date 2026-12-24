// Each `tests/*.rs` file is a separate crate, so a helper used by only some of them
// shows up as dead_code in the others. This is shared by design.
#![allow(dead_code)]

use std::fmt::Write as _;
use std::path::Path;
use std::process::{Command, Output};

use trunk_fixtures::cases::{CASES, Case};

pub(crate) fn case(name: &str) -> &'static Case {
    CASES
        .iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("{name} is not in CASES"))
}

/// The objects stored loose under `repo`'s fan-out directories, as opposed to packed.
pub(crate) fn loose_objects(repo: &Path) -> usize {
    std::fs::read_dir(repo.join(".git/objects"))
        .unwrap()
        .map(|dir| dir.unwrap())
        .filter(|dir| dir.file_name().len() == 2)
        .map(|dir| std::fs::read_dir(dir.path()).unwrap().count())
        .sum()
}

pub(crate) fn oracle(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("oracle")
        .join(format!("{name}.txt"));

    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// The differing lines between two corpus fingerprints, block by block, so a failure
/// names the repository and the line.
pub(crate) fn report(expected: &str, actual: &str) -> String {
    let blocks = |text: &str| {
        text.split("\n\n")
            .map(|block| {
                let mut lines = block.lines();
                let name = lines.next().unwrap_or_default().to_owned();
                (name, lines.map(str::to_owned).collect::<Vec<_>>())
            })
            .collect::<Vec<_>>()
    };
    let (expected, actual) = (blocks(expected), blocks(actual));
    let mut out = String::new();
    for (want, got) in expected.iter().zip(&actual) {
        if want == got {
            continue;
        }
        writeln!(out, "  {}", want.0).unwrap();
        let longest = want.1.len().max(got.1.len());
        for i in 0..longest {
            let (w, g) = (want.1.get(i), got.1.get(i));
            if w != g {
                writeln!(
                    out,
                    "    expected: {}\n    actual:   {}",
                    w.map_or("<none>", String::as_str),
                    g.map_or("<none>", String::as_str)
                )
                .unwrap();
            }
        }
    }
    if expected.len() != actual.len() {
        writeln!(
            out,
            "  expected {} blocks, got {}",
            expected.len(),
            actual.len()
        )
        .unwrap();
    }

    out
}

/// The `fixtures` binary, ready to run: a caller that needs to set the environment
/// the binary sees keeps that setup at its own call site.
pub(crate) fn fixtures_command(args: &[&std::ffi::OsStr]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fixtures"));
    command.args(args);

    command
}

/// The `fixtures` binary, run with the environment it inherits.
pub(crate) fn fixtures(args: &[&std::ffi::OsStr]) -> Output {
    fixtures_command(args).output().unwrap()
}
