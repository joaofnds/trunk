# Interaction performance

What the app's hot paths cost, what was decided about each, and what was tried and dropped.
Read the entry for a path before you change how it reads, lays out or paints.
[performance-patterns.md](performance-patterns.md) holds the slow patterns to keep out of new
code, and [performance-instrumentation.md](performance-instrumentation.md) says how to measure.

The numbers come from an Apple M5 Pro with 48 GB, in November 2026, unless an entry says
otherwise. "Release" is optimized Rust and "debug" is debug Rust, both under the production
frontend. A time runs from the input until the page holds the result, so it leaves out the
paint. Nobody has measured how often people do any of this.

Try a dropped idea again when you have a new explanation for the cost, or a workload unlike
the one measured here. An entry names anything more specific that would reopen it.

## Selecting a commit does not wait for its statistics

`readCommitDetails` in `src/lib/diff/revision-details.svelte.ts` asks for a commit's files,
details and statistics together, and shows the first two as soon as both arrive. Medians of
four launches on commits of 1,000 changed files, release:

| Selection | Waiting for statistics | Not waiting |
| --- | --- | --- |
| First | 215 ms | 86 ms |
| Another commit | 133.5 ms | 11 ms |
| Back to a commit seen before | 8.75 ms | 9.25 ms |

Narrow commits gain less. In an earlier run the first selection went from 30.5 to 19.5 ms at
100 files and from 13 to 11.5 ms at 10. The price is that the row is highlighted only when the
details arrive, 8.25 ms after the click on a return where it was 0.5 ms. No CPU time is saved.

Showing the new details sooner by clearing or hiding the old ones was dropped, because it
slowed every return. A return took about 10 to 12 ms before. Mounting the panel again took 34 to
36 ms, and hiding it took 33 to 36 ms. A hidden wrapper looked fast but raised the CPU time of a
return from about 28 to 67 ms.

## Opening a file costs what its highlighting costs

A 6,000-line file with no highlighting showed its rows 6 to 23 ms after the click, release.
Reading a highlighted 4,800-line TypeScript file, with edits at lines 1 and 4,300, took the
backend this long in two launches each, release:

| View | One parse per side | One parse per cluster of changes |
| --- | --- | --- |
| Hunks | 216 and 233 ms | 18 and 31 ms |
| Whole file | 243 and 252 ms | 138 and 163 ms |

One parse per cluster is what ships. [diff-highlighting.md](architecture/diff-highlighting.md)
has the rule, and the December changes to it that these numbers leave out. The whole-file view of
a highlighted file near the 5,000-line cap is the slowest open measured. Making it faster means
showing code before its colors, which changes the backend's reply and the frontend. That waits
until slow whole-file opens come up in ordinary work.

`RevisionDiff.reuse` in `src/lib/diff/revision-diff.svelte.ts` keeps the diffs already read for
the commit on show, so going back to a file took 5.5 ms against 27 ms for a new one. The view
takes its mode, hunks or whole file, from the diff it holds (`loadedModeFor` in
`src/lib/diff/loaded-diffs.ts`). When the mode came from the last read instead, a file's hunks
showed under the whole-file controls.

## Everyday actions are quick enough to leave alone

Medians of four release launches on a small repository. Rows marked * come from the run before:

| Action | Time |
| --- | --- |
| Open a first file, then another | 38 ms, 27 ms |
| Stage, unstage a line | 14 ms, 8 ms |
| Stage, unstage a hunk | 11 ms, 5.5 ms |
| Open a second repository, return to it * | 20 ms, 4 ms |
| Open the review, return to it * | 9 ms, 4 ms |
| Search the history * | 205 ms, of which 200 ms is the pause after typing |

After the first, a commit reached the graph 29 to 37 ms after the click, debug, with no hooks or
signing. Comparing commits, stepping through hunks, changing the diff's layout, the merge
editor's actions, cherry-pick, revert, rebase, reset and stash each took under 100 ms on small
repositories, in one debug launch each.

None of these needs another cache, delay or prefetch. Keep the reuse of loaded diffs, the visited
tabs that stay mounted and the refreshes that share one read
([overview.md](architecture/overview.md)).

A session's first git command used to wait for the user's login shell to report its PATH, so the
first merge took 180 to 185 ms and the next 28 ms, on an Apple Silicon laptop.
`resolve_in_background` in `src-tauri/src/shell_env.rs` asks at launch, and the first takes 28
to 31 ms.

## Scrolling draws at the display's rate on macOS

WebKit updates a page about 60 times a second unless a private preference is turned off.
`src-tauri/src/macos_webview.rs` turns it off before the main WebView exists, because turning
it off afterwards changed nothing. Over four pairs of release runs, a scrolled diff changed on
screen every 8.903 ms instead of every 17.820 ms, and each run of about four seconds used 153.9
to 355.3 ms more CPU time.

The preference covers the whole window, so scrolling the graph costs 212.0 to 254.1 ms more CPU
time over four seconds too. The graph drew just as often either way at the time. Where the
preference is missing, the app keeps WebKit's default. No older macOS was tried.

Rows of the diff and the graph are painted in a surface that stays still while the list
scrolls. Before the graph had it, fast flings blanked 20 of 2,549 frames, and none of 1,661
afterwards. [diff-virtualization.md](architecture/diff-virtualization.md) has the design.

Dropped:

- **CSS scroll-driven animations** drew as often, every 8.966 and 8.901 ms, but left blank
  rows. A moving layer blanked in all three fast flings, by up to 336 px. With the page's
  process stopped for 100 ms, a full-height layer blanked 13 of 545 frames, moving only the
  mounted rows blanked 4 of 518, and removing the clipping parent blanked 2 of 498. What ships
  blanked none in either test. Placing the rows in the window's own coordinates was never
  properly tried, so that version is still open.
- **Skipping list updates whose range had not changed**, and holding range updates back while
  the list moves, showed no gain in response.

## The graph's scroll hitch has not come back

In September 2026 three of twelve long scrolls had a burst of ten or eleven frames slower than
25 ms. Ten comparable scrolls at 60 Hz and ten at 120 Hz had none, and neither did three runs
that each crossed four page loads. A 24-second trackpad scroll across 21 page loads had two slow
frames, 58 and 59 ms, each alone, and nobody felt a hitch. So nothing was changed. At 95%
confidence that rules out a hitch in more than 25.9% of scrolls and no less, so look again when a
trace catches one.

## Lists of changed files build only the rows in sight

Opening a commit of 5,000 files froze the window for 382 ms when every row was built, and for
40 ms now, debug. `FileListWindow` in `src/lib/files/file-list-window.svelte.ts` builds the rows
in sight and as many again on each side, with spacers for the rest.

At 1,000 files a first version showed the commit in 18 ms instead of 83.5, release, and was
dropped, because the whole list went blank with the page's process stopped for 100 ms. A second
version that painted in a still surface used 27.23 to 37.71% more CPU time while scrolling, and
a smaller surface cost about the same. No such stop is recorded for the list that ships.

`src/components/FindPalette.svelte` does the same for the file finder. With 8,002 tracked files,
debug, it was ready to type in after 3 ms instead of 114 and 115, and its list was full after 44
and 50 ms instead of 202 and 203.

## An action on many files is one command and one index write

A command per file read and wrote the whole index each time. In a repository of 20,200 files
the backend alone took this long on average, release:

| Files | Resolve, one each | Resolve, together | Discard, one each | Discard, together |
| --- | --- | --- | --- | --- |
| 20 | 170 ms | 12 ms | 170 ms | 10.8 ms |
| 200 | 2.63 s (1.72 to 3.58) | 50 ms | 1.85 s | 33 ms |

Discards also ran in parallel and collided: of 40 at once, 34 or 35 failed on `index.lock` after
they had already discarded the file. The frontend now sends one command, such as `stage_files`.

Two actions can still overlap, so `src-tauri/git/src/write_gate.rs` lets one command at a time
write a repository. Without it, an Unstage clicked during a 3.6 s Stage All was undone without a
word. The price is waiting: a Stage clicked during a pull or a slow pre-commit hook runs when
that ends.

## A change made outside the app shows in about 30 ms

A new file reached the staging panel 27 to 37 ms after it was written, debug. Two fixed delays
in a row used to make it 508 to 525 ms in eleven of twelve trials.
[overview.md](architecture/overview.md) describes the batching under Filesystem Change Path. How
long a rebase in a terminal holds a refresh back is unmeasured.

Ignored build output has to stay cheap, because a build writes it constantly. With 20,000
tracked files and an ignored file written every 10 ms for 15 s, the app used 5.87 to 5.92 s of
CPU time when it parsed the index for every batch, and 0.58 and 0.59 s now that the watcher
keeps it, debug. Keeping the open repository as well used 0.27 and 0.29 s. That was dropped
because libgit2 reads `core.excludesFile` and `core.ignoreCase` once per handle, so its answers
went stale.

## A save in a large repository costs several scans at once

An edit reached the staging list in 91 to 110 ms with 20,000 tracked files, and in 31 to 51 ms
with 30, release. A save starts several reads of the working tree together: the status, whether
the tree is dirty, and the size of its changes.

Sharing one scan between them was dropped. At 20,000 files the status took 66.6 to 70.2 ms
beside the size of the changes alone, no faster than the 65.4 to 72.8 ms beside all three other
reads of the time. Dropping one of those, the count of changed files, gave 54.2 to 57.3 ms and
has been done. A parallel scan looks like the larger gain, since at 100,000 files git's own took
100 ms and libgit2's about twice that. It waits for a repository that needs it, and the largest
in use here had 8,655 files.

A background fetch from a local server does not slow the edit down. With 20,000 files, release,
it showed in 154.7 to 167.0 ms with no fetch and in 143.5 to 163.2 ms during one. Refresh the
index of a repository you copy for a measurement, with `git update-index --really-refresh`.
Without that the same edits took 1,459.1 to 1,532.4 ms.

## The graph rebuilds from what it already read

[commit-graph.md](architecture/commit-graph.md) describes how the graph remembers commits and
which layout it makes first. In the backend alone, release:

| | Before | After |
| --- | --- | --- |
| Reading history after a commit, 30,000 commits | 94.2 to 114.4 ms | 7.1 to 8.8 ms |
| Layout before the graph shows, 300,000 commits | 377.7 to 408.4 ms | 153.0 to 172.5 ms |

The first read of a session is the cost that remains, 111.6 to 124.8 ms at 30,000 commits and
about 1.09 s at 300,000. The commit-graph file git writes by default does not help, because
libgit2 1.9 rejects it: walking 300,000 commits took 835.9 to 841.6 ms with one and 830.4 to
833.6 ms without. Only the older version 1 format helped, at 82.9 to 93.3 ms. The graph also
reads every commit's message, and a walk that does so took 989.5 to 1,004.8 ms.

So a faster first read needs a commit-graph reader of Trunk's own, and messages read after the
first page, which search would then wait for. The deepest repository in use here had 5,077
commits, so this waits for a much deeper one. Two smaller gains were not taken: turning off
libgit2's hash checks, 2 to 10% of the read, and a faster hasher, 12 to 18% of a layout.

## Not measured

- The merge editor in the WebView. Its backend read a conflict in 11.5 ms at 20,000 lines and
  500 conflicts, and in 57 ms at 100,000 lines and 2,500 conflicts, release.
- How the review grows. An archived review of 15 threads opened in 15 to 20 ms, debug, on a
  machine nobody recorded.
- Memory over a long session, energy use, and the delay between a trackpad and the screen.
- Real repositories of 300,000 commits or 20,000 files. The ones here were generated.

## The old tools and data

`9461e2cd1` is the last commit with the recorders (`scripts/diff-scroll`,
`scripts/interaction-performance`). `8c60f94ef` still holds the full record and its data.
