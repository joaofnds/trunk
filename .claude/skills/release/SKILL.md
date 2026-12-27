---
name: release
description: >
  Cut a Trunk release. Run the local CI proxy, push main, watch CI go green, then
  bump the version manifests with `just release-bump` and push that commit and its tag,
  which triggers the release build. Bump level is major, minor, or patch, default
  patch. HALT on any failure, and never tag a red or unverified commit. Add
  `--quick` to skip the baseline check, the local CI proxy, and watching the
  release build, when the caller has already verified the tree and wants the tag
  the moment CI clears.
argument-hint: "[major | minor | patch] [--quick]"
disable-model-invocation: true
allowed-tools: Bash, Read
---

# Release

Cut a release the way Trunk ships. A release is a `v*` git tag pushed to a commit
on `main` (`.github/workflows/release.yml`, `on: push: tags: v*`). The tag names
the GitHub release and the Homebrew URL.

The tagged commit must carry the matching version in its manifests. Tauri names
every bundle from `src-tauri/tauri.conf.json`, so a tag cut from a commit that
still holds an older version ships artifacts named for that older version, and two
releases then produce identical filenames. `just release-bump <level>` works out
the next version, writes it into all four manifests, and commits them. Never edit
those four files by hand, so all four stay in lockstep and the commit is shaped the
way phase 4 checks for.

The tagged commit is one commit ahead of what CI verified, because the bump is
made after CI goes green. That is only safe while the bump commit changes nothing
but version fields, so phase 4 checks its diff against exactly the four manifest
paths and HALTs on anything else.

## Arguments

The bump level: `major` | `minor` | `patch`. Default `patch` if omitted. HALT on
any other token, on a second bump level, and on a repeated `--quick`.

An optional `--quick` flag skips phase 1 (baseline CI check), the local checks in
phase 2, and the release-build watch at the end of phase 4. Use it only when the
tree is already known clean and in sync with origin, because `--quick` checks
neither. Phase 3 (push, watch CI on the pushed commit, HALT on red) and phase 4's
bump, tag read-back, and diff check are unchanged.

The branch check in phase 2 runs even under `--quick`, because phase 3 pushes the
`main` ref while reading HEAD for the SHA it watches. On any other branch those are
different commits, and the skill would watch CI for a commit it never pushed.

`--quick` may appear before or after the bump level, or alone (bump level then
defaults to `patch`): `minor --quick`, `--quick minor`, and `--quick` are all the
same request with bump `minor`, `minor`, and `patch` respectively.

## The prime directive: halt on anything wrong

If CI is not green, if a local check fails, if the tree/branch is not in the
expected state, if a git or `gh` command errors, or if anything is ambiguous,
**stop immediately, report exactly what failed, and take no further git action.**
Never create or push a tag unless phase 3 (real CI on the commit the bump sits on)
finished fully green.

## Steps

The workflow has four phases: (1) baseline CI is green, (2) we are green locally
and ready to push, (3) push and watch CI go green, (4) bump the version, push that
commit and its tag, and watch the release build. With `--quick`, skip phase 1 and
all of phase 2 but its branch check, run phase 3 unchanged, then run phase 4 up
through the tag push but skip the release-build watch at its end.

### 1. Make sure CI is currently green

Skip this phase with `--quick`.

Before doing any work, confirm `main` is not already broken, since a release must
never stack on a red baseline. Gate on the CI workflow.
- `gh run list --branch main --workflow ci.yml -L1 --json databaseId,status,conclusion`
- If the latest run is still in progress, watch it to completion by its id:
  `gh run watch <databaseId> --exit-status`.
- If it concluded anything other than `success` → **HALT**. Report that `main` is
  red and that it must be fixed before releasing.

### 2. Make sure we are green locally and ready to push

Under `--quick`, run the branch check below and skip the rest of this phase.

Any check that fails → **HALT**.
- On `main`: `git rev-parse --abbrev-ref HEAD` must print `main`. This one runs
  even under `--quick`, because phase 3 pushes `main` and watches HEAD.
- Clean tree: `git status --porcelain` must be empty. A release tags a specific
  committed state; uncommitted work means the tag would not reflect what CI
  tested. If dirty, HALT and tell the user to commit or stash first.
- In sync with origin: `git fetch origin`, then confirm local `main` is not behind
  or diverged from `origin/main`
  (`git rev-list --left-right --count origin/main...HEAD` → left count must be
  `0`). Behind/diverged → HALT. (Being *ahead* is expected, since those are the commits
  we are about to push.)
- Local CI proxy. Run the same gates CI runs, so we catch failures before pushing:
  - `just check`.
  - `just bench-check` (CI compile-checks benchmarks; `just check` does not).

  Any non-zero exit → **HALT** and show the failing output. Do not push.

### 3. Push and watch CI until it is green

- `git push origin main` (a no-op if there is nothing to push, which is fine, since we
  then tag the already-green HEAD).
- `SHA=$(git rev-parse HEAD)`, the commit CI verifies and the parent of the commit
  we tag.
  Everything downstream is anchored to this SHA.
- Poll for the commit's runs, which right after a push may not be created yet:
  `gh run list --commit "$SHA" --json databaseId,workflowName,status,conclusion --limit 20`
  Retry every 10s, up to ~30 times (5 min). If the `CI` run never appears →
  **HALT** rather than spin forever.
- Gate on the CI workflow, as in step 1. Take only its newest
  run (highest `databaseId`): `cancel-in-progress: true` can leave older
  *cancelled* attempts for the same SHA, and watching those would false-HALT a
  genuinely green commit.
- Watch that run: `gh run watch <databaseId> --exit-status` (exits non-zero if it
  fails).
- **If it fails or `gh` reports non-success → HALT.** Do NOT tag. Cite the run
  (`gh run view <id> --web`).
- Only when the CI run concludes `success` do you proceed to phase 4.

### 4. Bump the version, then push the commit and its tag

- **Say what you are about to cut.** `mise exec -- bun run scripts/release-next.ts
  <level>` prints the version the bump will take, and writes nothing. State it and
  the bump level to the user before the bump runs, so a wrong level is caught while
  nothing has been committed. HALT if it exits non-zero, which means the level or
  the tag history was not what this skill expected.
- **HALT if that version's tag already exists**
  (`git rev-parse -q --verify "refs/tags/v<version>"` succeeds). The recipe creates
  the tag last, after it has written four files and committed them, so a tag
  collision discovered there leaves a bump commit with no tag on it, which takes
  hand recovery.
- **Run the bump.** `mise exec -- just release-bump <level>`. It computes the same
  version again, then runs `just release-checks`, the advisory scan and the two checks
  that start the app, so give the command ten minutes. Only once they pass does it
  write the version into `package.json`, `src-tauri/Cargo.toml`,
  `src-tauri/Cargo.lock` and `src-tauri/tauri.conf.json`, commit them, and create
  the matching `v` tag locally. The version arithmetic lives in `scripts/release.ts`
  under unit test, so never compute the version here and never pass one to
  `just release` by hand. It refuses a dirty tree, an unrecognized level, a HEAD
  that is already an untagged bump commit, and a version that is not an increment
  over both the newest release tag and the version in the manifests. HALT on a
  non-zero exit and report its message rather than picking a version yourself.
- **Read back the tag it cut.** `TAG=$(git tag --points-at HEAD --list 'v*')`, which
  lists only release-shaped tags on the bump commit and so cannot pick up an
  unrelated tag the way `git describe --exact-match` does. HALT unless it is exactly
  one line matching `^v[0-9]+\.[0-9]+\.[0-9]+$`, since every later step names this
  tag and the release is cut from whatever it holds.
- **Verify the bump commit before pushing it.** It must contain nothing but the
  version change, since CI never saw it:
  - `git diff --name-only HEAD~1 HEAD` must list exactly `package.json`,
    `src-tauri/Cargo.lock`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`.
    Any other path, or a missing one → HALT.
  - `git rev-parse HEAD~1` must equal `$SHA`, the commit CI verified. If it does
    not, something landed between phase 3 and here → HALT.
- **Push the commit, then the tag:**
  - `git push origin main`, the bump commit. Push it before the tag, so the
    tagged commit is reachable on `main` and the release is never cut from a commit
    that exists only locally.
  - This push starts a CI run on the bump commit. Push the tag without waiting for
    it, since the release publishes only once that run passes.
  - If the tag push below fails, stop and report both the pushed commit and the
    missing tag. `main` now carries a bump commit with no release. Recovering means
    pushing the tag the recipe already made, never running this skill again, which
    would compute a further version and stack a second bump on top.
  - `git push origin "$TAG"`, which triggers `release.yml`.
- **Watch the release build to completion.** With `--quick`, report the pushed tag
  and stop instead. Otherwise find the release run for the tagged commit, filtering
  by the bump commit's SHA (`git rev-parse HEAD`) rather than `--limit 1`
  (a prior release run can win that race):
  `gh run list --workflow release.yml --commit "$(git rev-parse HEAD)" --json databaseId,status`
  (poll until it appears). Then `gh run watch <databaseId> --exit-status`. If it
  fails, report the failure and URL (`gh run view <id> --web`). Then repair it
  as `docs/release.md` says under Recovering from a failed run.
