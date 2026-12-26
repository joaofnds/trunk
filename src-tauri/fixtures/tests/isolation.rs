//! Nothing in the operator's global git configuration reaches a fixture. libgit2 locates
//! its global and XDG config files through HOME and reads neither `GIT_CONFIG_GLOBAL` nor
//! `GIT_CONFIG_SYSTEM` on this crate's open path; the binary blanks the search
//! paths before opening any repository, and this test is what proves it for the global and
//! XDG levels. The system level (/etc/gitconfig) cannot be planted from a test and is
//! covered only by the oracle comparison on a machine that has one.
//!
//! The binary is spawned rather than built in-process: libgit2's search paths are
//! process-global and set once, so a HOME set from inside a test process that already
//! opened a repository would prove nothing.

mod common;
#[path = "isolation/hostile_home.rs"]
mod hostile_home;

use trunk_fixtures::fingerprint;

use common::case;
use common::oracles::{oracle, report};
use hostile_home::{build_under, hostile_home};

/// The cases a setting in [`hostile_home`] moves when isolation is off. The isolation is
/// process-wide, so a case none of those settings reaches proves nothing.
const CASES_UNDER_TEST: [&str; 2] = ["09-kitchen-sink", "04-graph-lanes"];

#[test]
fn a_hostile_home_builds_the_corpus_the_oracle_holds() {
    trunk_fixtures::isolate();
    let home = tempfile::tempdir().unwrap();
    hostile_home(home.path());
    let out = tempfile::tempdir().unwrap();

    build_under(home.path(), out.path());

    let mut differences = Vec::new();
    for name in CASES_UNDER_TEST {
        let built = fingerprint::fingerprint(out.path(), case(name).repos).unwrap();
        if built != oracle(name) {
            differences.push(format!(
                "{name} differs from its oracle:\n{}",
                report(&oracle(name), &built)
            ));
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
