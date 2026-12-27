# Cutting a release

`just release-bump <major|minor|patch>` and `just release <version>` are the only ways to
bump the app's version. Tauri names every bundle from the `version` field of
`src-tauri/tauri.conf.json`, and the release workflow (`.github/workflows/release.yml`)
writes the same field into the addresses the Homebrew cask downloads from. A version changed
by hand can differ from the tag, and then those addresses lead nowhere.

## What it does

1. Refuses if the working tree is dirty (`git status --porcelain`), so a tag is always
   cut from exactly what it claims to ship.
2. Runs `just release-checks`: the advisory scan, and the two drive checks, which start the
   app and use its real menus, dialogs and windows
   ([build environment](build-environment.md)). They run here because `just check` and CI
   leave out what needs a Mac's screen, and before the bump so a failure costs no version.
   They take about two minutes, and need macOS and `cargo install cargo-audit`.
3. Refuses if `<version>` is not above both the version in `src-tauri/tauri.conf.json` and
   every release tag. The three numbers are compared one by one, so `0.10.0` is above `0.9.0`.
4. Writes `<version>` into four files in lockstep: `package.json`,
   `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` (the workspace member's own pinned
   entry — cargo silently rewrites this back to the on-disk `Cargo.toml` version on the
   next `cargo check`/`build` if it's left behind, so it has to move in the same commit),
   and `src-tauri/tauri.conf.json`.
5. Commits exactly those files as `chore(release): bump version to <version>`.
6. Tags the commit `v<version>`, matching the existing tag convention the release
   workflow's `on: push: tags: ['v*']` trigger expects.

The version bump and the tag push are separate steps on purpose: the recipe never
pushes. Push the commit and the tag yourself once you're ready to cut the release.

## Choosing the version for you

`just release-bump major|minor|patch` computes the next version from the newest release
tag and hands it to `just release`, so the level is the only thing a caller decides.

An unrecognized level is refused before any git command runs, so the argument never
reaches `git commit` or `git tag`.

## Recovering from a failed run

If the recipe dies after committing but before tagging, a re-run refuses rather than
committing a second bump on top of the first: it recognizes a HEAD commit whose subject is
`chore(release): bump version to <version>` with no matching `v<version>` tag, and tells you
to tag it by hand or reset past it.

If pushing the tag fails, push it again and never re-run the recipe. The tag is already on
your machine, so a re-run takes the bump for a finished release and commits the next version
on top of it.

The release workflow's build jobs retry `tauri build` once on their own, after deleting
`src-tauri/target`, and annotate the run with a warning when they do. The clean comes first
because a build script binary whose bytes are not a valid executable fails with `exit
status: 126` and `cannot execute binary file`, and when cargo's own hashed copy of it is
bad too, a retry in the same target directory runs it again. That is why tauri-action's
`retryAttempts` alone does not cover it. Before deleting, the step lists every build
script binary's size and first bytes under a collapsed group in the log, the only record
of the failing file once the runner is gone. A job that fails both attempts has a real
failure, so fix it on `main` and cut the next patch release. The tag stays where it is
and its draft is never published. When a run fails some other way, re-run
its failed jobs (`gh run rerun <run-id> --failed`), and when `ci-passed` failed, re-run
the commit's CI first, as Nothing publishes until CI passes says. `publish` waits for every build, and
tauri-action replaces an asset already on the draft release, so the re-run is safe.

## One draft holds every build's files

The `draft` job creates the release as a draft before any build starts, and hands its id to
the builds, which upload to that id. Left to look the draft up by tag, two builds that
finish together both find none and create one each, and `publish` ships whichever GitHub
returns for the tag, without the other's installers. A re-run finds the draft again.
`draft` refuses a tag whose release is published, because uploading there would replace
files users already download.

## The Homebrew cask only moves forward

`update-tap` pins every release as `trunk@<version>`, and points `trunk` at it unless the
tap already serves a newer version there. It is safe to re-run, whichever release went out
since, and does nothing when the tap already has the release's casks. When two releases
push to the tap at once, the second push is refused and its job fails, so re-run that job.
A re-run uses the scripts of its own tag, so `update-tap` of v0.86.6 or older still moves
`trunk` back to that version.

## Nothing publishes until CI passes

`ci-passed` waits for the CI run of the tagged commit, and `publish` waits for `ci-passed`,
so a release whose checks failed stays a draft no user is offered. CI takes less time than
the builds, so a release whose checks pass is not held up by it.

When CI on that commit failed for a reason outside the commit, re-run it with
`gh run rerun <ci-run-id> --failed`, wait for it to pass, and re-run the release's failed
jobs. A commit that only its tag pushed, and no push to main ended on, never gets a CI run,
and `ci-passed` gives up on it after an hour.

## Nothing publishes with a known advisory

The `advisories` job runs the `Security` workflow on the tagged commit and `publish` waits
for it, because an advisory can come out after the last scan. The scan of the Rust crates
fails on a vulnerability and lists a yanked or unmaintained crate as a warning. The scan of
the JavaScript packages fails on any advisory.

When it fails, update the dependency on `main` and cut the next patch release, since the tag
keeps the dependencies it has. When no fixed version exists, write the exception down: add
`--ignore <advisory id>` to that scan's recipe in the justfile, `cargo-audit` or `bun-audit`,
under a comment that says why Trunk can ship with it and what will end the exception. The
scan before a release, the one after a push and `just audit` all read that line. Take it out
once a fixed version exists.

## The Nix flake

`nix run github:joaofnds/trunk/nix` installs the latest release's own files, and
`nix run github:joaofnds/trunk/nix-v<version>` those of one release. The `nix` branch and
each `nix-v<version>` tag hold main's `nix/` folder at their root plus `release.json`, the
version, addresses and hashes that `scripts/nix-release.sh` reads from the release.

`update-flake` runs after `publish`, because the hashes exist only once the release is
built. It runs its own release through Nix on Linux, then `scripts/nix-publish.sh` tags it
and, when it is still the latest release, moves the branch to it. Neither the branch nor the
tags are protected, so the workflow's own token can push them. Nothing waits for the job:
when it fails, the branch keeps installing the release before. Re-run it with
`gh run rerun <run-id> --failed`.

The branch only moves forward, whichever release's job runs last, and a re-run does nothing
once the release has its tag. The tag and the branch are pushed together or not at all, so
when two releases push at once, the second push is refused and its job fails. Re-run that
job.

The flake covers the systems the script lists: Apple Silicon and x86 Linux. The release has
no file for ARM Linux, and nixpkgs no longer supports Intel Macs.

To try a change to the flake, run `scripts/nix-release.sh > nix/release.json`, which git
ignores, then `nix run path:nix`.

## Build cache

A tag build restores compiled dependencies from a cache it cannot save, because GitHub
lets a cache saved from a tag be read only by that same tag. The release workflow's
`warm-cache` job saves that cache from main instead, once a day on a schedule, with a
read-only token. It runs the same setup steps as the tag build, since rust-cache keys the
entry on the toolchains and environment those steps leave, then only looks the key up.
When the entry exists it stops there. When it does not, it compiles every target with
`tauri build --no-bundle` from a clean target directory and saves the dependencies.

Package versions do not enter the key, so a version bump keeps the cache. A dependency
change does change it, and so does a new Rust preinstalled on a GitHub runner image,
because rust-cache hashes every installed toolchain. A tag build in the day between such
a change and the next scheduled run restores an older entry for the same toolchains if
one exists, and otherwise compiles cold.

GitHub keeps 10 GB of caches and evicts the one read longest ago, which between two releases
is a release's. One set of every cache this repository saves takes about 8 GB, so the `Caches`
workflow deletes each cache of main that a newer one replaces, after every run of CI on main
and every scheduled `warm-cache`.

A release binary therefore links dependency objects compiled by an earlier scheduled run
on main, not only ones compiled from source in its own job. A build failure caused by a
bad cached build script still recovers through the clean retry above. To make the next
scheduled run rebuild an entry from scratch, delete it with `gh cache delete <key>`; its
key starts with `v0-rust-release-`.

## Version logic

The pure bump-and-validate logic lives in `scripts/release.ts`, unit-tested in
`scripts/release.test.ts`. The thin CLI wrappers the justfile recipes invoke are
`scripts/release-apply.ts` and `scripts/release-next.ts`; the git plumbing (dirty check,
partial-failure detection, commit, tag) stays in the justfile recipe itself.
