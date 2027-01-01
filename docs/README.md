# Trunk docs

Reference material that outlives the change that produced it. Anything scoped to one task,
such as a spec, a plan or a review report, stays in the gitignored `.boris/` tree instead.

## Architecture

| Doc | What it answers |
|-----|-----------------|
| [architecture/updater.md](architecture/updater.md) | How the app updates itself, which copies can, and what happens when an update does not take. |
| [updater-release.md](updater-release.md) | How a release feeds the in-app updater, and what to check before you turn on a target or touch the signing key. |
| [../GLOSSARY.md](../GLOSSARY.md) | What the project's domain terms mean, to read first and add to when you learn one. |
| [development-terms.md](development-terms.md) | What the words for the project's own machinery mean when code or a test uses one. |
| [code-style.md](code-style.md) | How the code is written, which check refuses what is not, and what only a reader can judge, to read before you write any. |
| [design-system.md](design-system.md) | Which tokens, primitives and rules to build UI from, to read before you write markup or a `<style>` block. |
| [architecture/commit-graph.md](architecture/commit-graph.md) | How the graph goes from Git history to SVG, to read before you change lanes, edges or how a commit is drawn. |
| [architecture/diff-highlighting.md](architecture/diff-highlighting.md) | What coloring a diff costs and what bounds it, to read before you touch `syntax.rs` or how a diff gets its colors. |
| [architecture/diff-virtualization.md](architecture/diff-virtualization.md) | How the diff views draw only the rows in sight, to read before you change a diff's geometry, scrolling or panning. |
| [architecture/scrollbars.md](architecture/scrollbars.md) | Why the app paints its own scrollbars, to read before you change a scroller, a thumb or how a pan takes the wheel. |
| [architecture/overview.md](architecture/overview.md) | What each crate and folder owns, and how the window, the application and the repository work together. |
| [performance-patterns.md](performance-patterns.md) | Which patterns were measured to be slow, in the app and in its checks, to review new code against. |
| [fixtures.md](fixtures.md) | Which repositories the tests run against and what each proves, to read before you add or change one. |
| [architecture/serve-wire.md](architecture/serve-wire.md) | What `trunk serve` and the Trunk viewing it send each other, to read before you change either end. |
| [review-cli.md](review-cli.md) | What the `trunk review` commands do and promise, to read before you extend them or change the review store. |
| [agent-guide.md](agent-guide.md) | How to set up a coding agent that answers review comments. |

## Decisions

| Doc | What it answers |
|-----|-----------------|
| [decisions/2026-06-20-pierre-diffs.md](decisions/2026-06-20-pierre-diffs.md) | Why Trunk colors diffs in Rust instead of adopting `@pierre/diffs`. |
| [decisions/2026-09-21-column-widths-are-measured-not-declared.md](decisions/2026-09-21-column-widths-are-measured-not-declared.md) | How the commit list's columns get their widths, pan sideways and cut text that does not fit. |
| [decisions/2026-08-31-snapshot-pin-sweep.md](decisions/2026-08-31-snapshot-pin-sweep.md) | When the snapshot behind a comment on uncommitted work may be let go. |
| [decisions/2026-09-01-rename-detection-and-the-pathspec-trap.md](decisions/2026-09-01-rename-detection-and-the-pathspec-trap.md) | How a renamed file becomes one entry, and why a diff of one file must not use a pathspec. |
| [decisions/2026-09-01-how-a-renamed-file-reads-on-one-row.md](decisions/2026-09-01-how-a-renamed-file-reads-on-one-row.md) | How a file list shows a path, and why a rename shows both. |
| [decisions/2026-09-02-fixtures-built-by-libgit2.md](decisions/2026-09-02-fixtures-built-by-libgit2.md) | Why the fixture repositories are built with git2, and where they differ from what git writes. |
| [decisions/2026-09-02-no-pre-commit-gate.md](decisions/2026-09-02-no-pre-commit-gate.md) | Why no hook stops a commit that fails `just check`, and what would reopen that. |
| [decisions/2026-09-02-redo-checks-position-and-repository.md](decisions/2026-09-02-redo-checks-position-and-repository.md) | Why Redo checks HEAD and the repository's path before it runs. |
| [decisions/2026-11-16-redo-restores-the-undone-commit.md](decisions/2026-11-16-redo-restores-the-undone-commit.md) | Why Redo puts back the exact commit Undo took instead of committing its message again. |
| [decisions/2026-11-20-undo-takes-back-a-commit-or-a-branch-delete.md](decisions/2026-11-20-undo-takes-back-a-commit-or-a-branch-delete.md) | What Undo takes back, and when it is not offered. |
| [decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md](decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md) | Why a repository on another machine is read by the Trunk installed there, and what the viewing machine keeps. |
| [decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md](decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md) | How machines find and reach each other, who is let in, and which routes stay open. |
| [decisions/2026-12-04-terminal-app-live-refresh-and-event-loop.md](decisions/2026-12-04-terminal-app-live-refresh-and-event-loop.md) | How the terminal app follows the repository and hands the terminal to an editor. |
| [decisions/2026-12-07-a-closed-tab-group-keeps-its-place-in-the-strip.md](decisions/2026-12-07-a-closed-tab-group-keeps-its-place-in-the-strip.md) | Where a closed tab group goes, and what brings it back or removes it. |
| [decisions/2026-12-08-each-machine-gets-a-tab-group-the-user-can-overrule.md](decisions/2026-12-08-each-machine-gets-a-tab-group-the-user-can-overrule.md) | Why each machine's tabs are grouped, and how the user overrules it. |
| [decisions/2026-12-10-text-selection-paint.md](decisions/2026-12-10-text-selection-paint.md) | What a selection can reach and copies, and why its band is fainter than in other editors. |
| [decisions/2026-12-27-code-draws-its-own-selection.md](decisions/2026-12-27-code-draws-its-own-selection.md) | Why each row of code paints its own part of a selection instead of WebKit. |
| [decisions/2026-11-19-heavy-ci-jobs-do-not-wait-for-the-fast-checks.md](decisions/2026-11-19-heavy-ci-jobs-do-not-wait-for-the-fast-checks.md) | Why every CI job starts at once, to read before you add `needs:` to one. |
| [decisions/2026-10-03-design-system-migration-pixels.md](decisions/2026-10-03-design-system-migration-pixels.md) | What moving the UI onto tokens and primitives was allowed to change on screen. |
| [decisions/2026-12-18-blame-runs-the-git-binary.md](decisions/2026-12-18-blame-runs-the-git-binary.md) | Why blame, line history and file history run git instead of libgit2. |
| [decisions/2026-12-26-trunk-installs-its-own-updates.md](decisions/2026-12-26-trunk-installs-its-own-updates.md) | Why every copy Trunk can replace updates itself, and why one key signs every package. |
| [decisions/2026-12-25-switching-runs-the-git-binary.md](decisions/2026-12-25-switching-runs-the-git-binary.md) | Why switching or creating a branch runs `git switch` instead of libgit2's checkout. |
| [decisions/2026-12-18-blame-answers-the-line-the-reader-clicks.md](decisions/2026-12-18-blame-answers-the-line-the-reader-clicks.md) | How a diff shows who wrote a line, and which version each kind of line is credited in. |
| [decisions/2026-12-18-reading-source-diffs.md](decisions/2026-12-18-reading-source-diffs.md) | How a source diff lines up edits, reveals the code around them and moves between changes. |
| [decisions/2026-12-18-syntax-on-changed-words.md](decisions/2026-12-18-syntax-on-changed-words.md) | How changed words keep their syntax colors, and the contrast those colors must meet. |
| [decisions/2026-09-05-text-on-a-word-patch-is-the-primary-color.md](decisions/2026-09-05-text-on-a-word-patch-is-the-primary-color.md) | Why changed words in rendered Markdown keep the primary text color. |

## Research

| Doc | What it answers |
|-----|-----------------|
| [research/large-file-diff-rendering.md](research/large-file-diff-rendering.md) | How other Git clients and editors keep large diffs fast, and which of their techniques Trunk tried. |
| [research/gitamine-graph-algorithm.md](research/gitamine-graph-algorithm.md) | How gitamine places branches in its graph, compared with Trunk. |

## Accessibility

The theme targets WCAG AAA for text contrast. `just contrast` is the gate: it reads the colors
from `src/tokens.css`, stacks them as the app does, and exits 1 if any pair misses its target. It
is part of `just check`. The pairs are in `scripts/contrast/pairs/`. Add one there when you add a
color token.

## Performance

| Doc | What it answers |
|-----|-----------------|
| [interaction-performance.md](interaction-performance.md) | What the app's hot paths cost and what was tried on each, to read before you change one. |
| [performance-instrumentation.md](performance-instrumentation.md) | How to time the running app with `just perf`, to read before you measure anything. |
| [build-environment.md](build-environment.md) | Why a build or a check is slow, and how an agent starts and drives the running app. |
| [release.md](release.md) | How to cut a release, and what the release recipe refuses. |
| [decisions/2026-10-09-release-builds-restore-a-daily-dependency-cache.md](decisions/2026-10-09-release-builds-restore-a-daily-dependency-cache.md) | Why a daily job saves the dependency cache that release builds restore. |
| [decisions/2026-09-04-release-builds-compile-cold.md](decisions/2026-09-04-release-builds-compile-cold.md) | Why release builds once compiled without a cache, which the 2026-10-09 record replaced. |

## Testing

| Doc | What it answers |
|-----|-----------------|
| [decisions/2026-08-31-test-only-api-on-production-types.md](decisions/2026-08-31-test-only-api-on-production-types.md) | How a test waits on async code without a deadline, to read before you add a method only tests call. |
| [decisions/2026-09-02-ring-tells-a-busy-subscriber-from-a-dead-one.md](decisions/2026-09-02-ring-tells-a-busy-subscriber-from-a-dead-one.md) | How the review store tells a busy listener from a dead one before it removes its socket. |
| [application-harness.md](application-harness.md) | How `just app-test` drives the real app and what it fakes, to read before you add a test under `tests/app/`. Also how `just bombadil` uses the app at random. |
| [commit-graph-mutation-ledger.md](commit-graph-mutation-ledger.md) | Which mutations of the commit graph its tests miss, and why each survivor cannot be killed. |
| [commit-graph-changelog.md](commit-graph-changelog.md) | Which graph golden changes were accepted and why, written only by `just graph-accept "<reason>"` because a red golden is a suspected defect. |
| [visual-regression.md](visual-regression.md) | How to run `just visual`, read a difference and accept a change, to read before you touch `tests/visual/`. |
| [visual-baseline-changelog.md](visual-baseline-changelog.md) | Which visual baseline changes were accepted and why, written only by `just visual-accept "<reason>"` and `just catalog-accept "<reason>"`. |
| [decisions/2026-09-26-visual-regression-baselines.md](decisions/2026-09-26-visual-regression-baselines.md) | What the visual suite captures and at what tolerance, and which of those choices are unsettled. |

## Retired planning tree

Trunk used GSD (`/gsd:*`) through v0.14. Its `.planning/` directory held milestone and phase
docs, quick tasks, resolved debug notes and closed todos, and was retired on 2026-08-02.
Everything not carried into this folder is still in git history:

```bash
git show 5fd4683:.planning/STATE.md            # read one file
git ls-tree -r --name-only 5fd4683 .planning   # list them all
```
