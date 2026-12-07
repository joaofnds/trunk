# Release builds compile cold; no warm cache job on main

Status: superseded, 2026-09-04.

## Context

Release run 33816721001 took 19 minutes wall clock, set by the Intel macOS build
at 1147s. Every release build compiles every dependency from source and always
would have under the configuration at the time.

The cause was not a slow compiler. `release.yml` set `save-if: github.ref_type ==
'tag'`, so each release saved a cache scoped to its own tag ref. GitHub Actions
only lets a run restore caches from its own ref or from the default branch, so a
cache written under `refs/tags/v0.38.0` was invisible to the `v0.39.0` run.
Confirmed three ways: the restore step logged "No cache found"; the API showed two
Darwin-x64 entries with identical keys under different tag refs; and both had
`last_accessed_at` equal to `created_at`, so neither was ever read.

The collateral damage was the real cost. Sixteen tag-scoped caches held 4.71GB of
the repository's 9GB budget. None could ever be restored, and they evicted the
main-scoped CI caches that are read on every push.

TRUNK-142 fixed that half (`save-if: "false"`, commit 011d3cb9) and the 16 dead
caches were deleted on João's direction. What stayed open was whether to make
release builds actually restore a cache.

## Decision

Release builds compile cold. No recurring `--release` build job is added to main
to warm a restorable cache.

Taken 2026-09-05 by the PM session under João's standing direction to use its
judgment on board organisation.

The alternative was a scheduled or push-triggered job on main running the same
`--release` build for all four targets, so a cache would exist under the default
branch where a tag run could read it.

## Consequences

Accepted: a release takes about 19 minutes and will keep taking it. Roughly 10
minutes of that is compile time a warm cache would remove.

Rejected because the trade is upside down at the current release cadence. The
warming job costs about 19 minutes of Intel runner time on every push to main to
save about 10 minutes on each release. Pushes to main vastly outnumber releases,
so the total runner time spent would rise, not fall, and the saving lands on the
one activity nobody is waiting on: a release is asynchronous, while a push to
main blocks the next commit.

It also re-introduces exactly the pressure that caused the original defect. The
warming job writes four large caches under main, against a 10GB budget that was
already being evicted when 4.71GB sat in dead entries.

What would reopen this: releases becoming frequent enough that 10 minutes each
adds up, or someone waiting on a release rather than starting it and walking
away. If it reopens, the shape is a scheduled build on main rather than one per
push, so the cost is bounded per day instead of per commit.

Not covered by this decision: dropping the Intel macOS target, which would halve
release wall clock outright. That is a product question about who can install
Trunk, not a build one, and it stays open for João.

Superseded on 2026-10-09 by [the daily release cache decision](2026-10-09-release-builds-restore-a-daily-dependency-cache.md), when both reopen conditions above held.
