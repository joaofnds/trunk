# Decision: how a test waits on async production code

Status: **decided**. Expose the affordance the test needs on the production
type, behind `#[cfg(test)]` where only its own crate's unit tests call it, and
behind a non-default `test-util` cargo feature where anything else does.
Date: 2026-08-31, revised 2026-12-27

## TL;DR

An async subsystem needs a way for tests to ask "are you done yet?" without a
wall-clock deadline. Put that affordance on the production type and gate it by
who calls it, so it compiles for the tests and is absent from the shipped
library:

- `#[cfg(test)]` where only the unit tests of the crate that owns it do. No other
  build can then turn it on, and the compiler refuses a caller outside the crate.
- The `test-util` cargo feature where another crate's tests, a suite in
  `src-tauri/tests/`, an example or a bench does. Each compiles this crate as an
  ordinary dependency, so `cfg(test)` is false while they build.

Do not redesign the production mechanism to make it observable when a gate would
do.

## The problem this solves

Tests that wait on a duration fail under load and pass for the wrong reason.
Two rounds of this in `reviewdb` (TRUNK-57 for the poll, TRUNK-59 for the event
feed) each ended the same way: the fix is a way for the test to observe what
the subsystem *did*, rather than to guess how long it takes.

That observation point has to live somewhere. The options, and why the feature
serves every caller outside the crate:

| Option | Cost |
|---|---|
| `#[cfg(test)]` on the method | None for the crate's own unit tests. It does not work for anything else: integration suites are separate crates, and the cfg is false when they compile the library. |
| Redesign so the state is observable through the normal API | Real work, and it warps the production design around a test's needs. For TRUNK-59 this meant a second unix socket and redoing the barrier's ordering proof. |
| **Non-default cargo feature** | A `#[cfg(feature = "test-util")]` per item, plus a dev-dependency that turns it on for tests. Nothing ships. |

## Prior art

Both of the languages this project touches solved it the same way, and neither
chose "redesign until it is observable".

**Tokio** puts `time::pause` and `time::advance` — real code that only tests
call — behind a non-default `test-util` feature. Availability is stated as
"available on crate features `test-util` and `time` only"; without them the
functions do not exist.

**Go** draws the line one level higher. `testing/synctest` (experimental in
1.24, stable in 1.25) exports `synctest.Wait`, which blocks until every other
goroutine in the bubble is *durably blocked*. That is the same job as a
barrier: wait for the system to be quiet rather than for a clock. Go puts it in
the test framework rather than on the type under test, which is available to
them because the runtime owns the scheduler. We do not own ours, so the
affordance lives on the type and the feature draws the line instead.

The common rule: **the line is drawn at what ships, not at what exists.** Test
code existing in the source tree is fine; test code existing in the binary is
not.

## How it is wired here

The crate that owns the affordance declares the feature. `trunk-review` has it
for the reviews other crates' tests build, `trunk-git` for its test repositories
and the graph's text dump, `trunk-watch` for the barrier a test starts a watch
behind, and the app for its own, a trust root the environment names among them.
Each manifest has:

```toml
[features]
test-util = []
```

and `src-tauri/Cargo.toml` turns them all on for its test and bench targets, the
app's own through a dev-dependency on itself:

```toml
[dev-dependencies]
trunk = { path = ".", features = ["test-util"] }
trunk-git = { path = "git", features = ["test-util"] }
trunk-review = { path = "review", features = ["test-util"] }
trunk-watch = { path = "watch", features = ["test-util"] }
```

A dev-dependency is the documented cargo mechanism for enabling a feature for
test targets only. With it in place, `just check` needs no extra flags, because
`cargo test` picks the feature up through the dev-dependency graph. An
affordance that both the owning crate's unit tests and another crate call, as
`test_repo` is, needs `#[cfg(any(test, feature = "test-util"))]`, because `cargo test -p
trunk-git` resolves that crate alone and leaves the feature off.

Gate the fields and channels too, not only the methods, or the default build
warns about members nothing reads.

## Verifying a gate, and the trap in it

Two guards hold the gate. `src-tauri/tests/suite/crate_layering.rs` fails when a
manifest turns `test-util` on in a normal or build dependency, or through another
feature. The release workflow runs `scripts/shipped-gate.sh` on each binary it
built and leaves the release a draft when one reads the environment's trust root.
Neither says that a new item carries its gate, which the check below does.

**Check the shipped library, not a dev target.** Examples and benches are dev
targets and *do* receive the unified feature, so a probe in `examples/` will
happily call a gated method. That says nothing about what ships. The `trunk`
binary `just app-test` builds is one of these too: cargo builds it in one
invocation with the `app_host` example, so `target/debug/trunk` carries the
feature, and the harness depends on that.

The check that means something:

```
cargo build --release --lib -p trunk-git -p trunk-review
nm target/release/libtrunk_review.rlib | grep -oE "11test_review"
nm target/release/libtrunk_git.rlib | grep -oE "9test_repo|11layout_dump"
```

Empty output from both, while `StoreEvents4recv` and `11blob_reader` are
present, is the proof. Run from `src-tauri`, or read the target directory
from `cargo metadata` when `CARGO_TARGET_DIR` is set. A generic function has no
symbol in the library until something calls it, so its absence there proves
nothing.

**There is no flag that builds the suites with the feature off.** The
dev-dependency is unconditional, so `--no-default-features` does not reach it —
`test-util` is not a *default* feature, it is enabled through a dependency
edge. `cargo build --tests --no-default-features` succeeds, and it succeeds
whether or not the gate works, so it proves nothing. To see the feature-off
compile error, remove the dev-dependency line temporarily; nothing else does
it.

Two probes were run during TRUNK-59 that each looked like proof and were not.
An `examples/` probe called a gated method successfully, suggesting the gate
did nothing; acting on it would have reverted a change that works. And the
`--no-default-features` build above was written into the first version of this
document as a reverse check, on the strength of an earlier run that had the
dev-dependency removed at the time. The general shape: a build that succeeds is
weak evidence about a gate, because it succeeds for many reasons. Inspect the
artifact.

## What this does not license

A gate is not a reason to add an affordance the tests do not need. Three
methods got one; a fourth (`recv_timeout`) had no callers left
once the tests stopped waiting on deadlines, and was deleted rather than gated.
