//! The binary is spawned rather than built in-process, because libgit2's search paths are
//! process-global and set once.
//!
//! The system level (/etc/gitconfig) cannot be planted from a test.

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
