# Release builds restore a dependency cache a daily job on main saves

Status: accepted, 2026-10-09.

## Context

Supersedes [the cold release build decision](2026-09-04-release-builds-compile-cold.md), which kept release builds cold and named what would reopen
it: releases frequent enough that their compile time adds up, or someone waiting on
a release. Both held on 2026-10-09. Ten releases ran between 2026-09-28 and
2026-10-09, and João directed: "The release step is taking way too long, can we
speed it up?", then "I still think that 12 minutes is something that we can
improve. So after the switch, please keep digging and improving."

Measured on release runs 37858832550 (v0.56.0) and 37992458631 (v0.56.1): every
build job logged "No cache found", and compiling Rust took about 10 minutes on
Windows, 7 on Apple Silicon and 6 on Linux, with bundling at 1 to 2 minutes. The
Intel macOS job took 15 to 25 minutes and set the release's length; commit 107676cb
moved it onto the Apple Silicon runner as a cross-compile.

A local cold cross-compile of x86_64-apple-darwin (8 jobs, Apple Silicon) took 85s,
of which the workspace's own crates took 32s, so cached dependencies remove roughly
60% of compile time. Vendored OpenSSL alone took 39s and sat on the critical path to
the app crate.

## Decision

A `warm-cache` job in `release.yml` runs once a day on main with a read-only token,
runs the tag build's setup steps unchanged, looks up the rust-cache key without
downloading, and on a miss builds every target from a clean target directory with
`tauri build --no-bundle` and saves the dependencies. Tag builds restore it.

Rejected:

- A run on every push to main, or on pushes touching Cargo files: every release
  bump commit touches both Cargo files without changing the key (rust-cache strips
  workspace versions), so it doubled runner use at each release and competed with
  the tag build for macOS runners. It also missed key changes from runner images.
- Saving from the tag build: GitHub lets only that same tag read it ([the cold release build decision](2026-09-04-release-builds-compile-cold.md)).
- Restoring an older entry before building on main: a build script that once
  tampered with `target/` would be saved again into every later entry. A clean build
  on each miss bounds that to one key.

## Consequences

- A new Rust preinstalled on a runner image changes the key, because rust-cache
  hashes every installed toolchain. Tags pushed within the day before the next
  scheduled run compile cold.
- Four release entries join the repository's cache budget, and GitHub evicts them
  first, because nothing reads them between releases. Stale CI entries filled the
  budget on most days, so `.github/workflows/caches.yml` deletes each entry of main
  that a newer one replaces. An evicted release entry costs one cold release and is
  rebuilt by the next day's run.
- Release binaries link dependency objects compiled by an earlier scheduled run on
  main. Recorded in `docs/release.md` §Build cache with how to force a rebuild.
- A build job that restores its entry takes about 5 minutes in "Build and upload", and
  one that finds none 11 to 13, measured on the runs of v0.86.6 and v0.86.5.
