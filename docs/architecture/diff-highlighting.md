# Diff syntax highlighting: the cost model

What highlighting a diff actually costs, which guards bound it, and which optimisations were
measured and rejected. Read this before changing anything in `src-tauri/src/syntax.rs` or
the enrichment path in `src-tauri/src/file_diff/highlighting.rs`.

## The shape of the work

Highlighting runs in Rust, never in the frontend. `syntax.rs` builds a syntect
`HighlightLines` from the `two-face` extra-newlines syntax set and a theme of our own, and feeds
it one line at a time. The theme is the table `CLASSES` in `syntax/theme.rs`, which gives each
CSS class the grammar scopes that take it. syntect hands back a style and never the rule behind
it, so each rule's foreground holds its place in the table instead of a colour. The frontend
receives spans with class names, gives each class its colour in `src/tokens.css`, and
does no parsing of its own.

syntect's parser is a sequential state machine: line N's parse state is the output of line
N-1. What that state actually depends on, though, is what the line is inside of, not every line
above it. So for each line the diff needs, the highlighter first reads the lines that opened
what the window is inside of, wherever they are, then a fixed number of lines above the needed
one. Both are parsed for their state and dropped.

[`opening.rs`](../../src-tauri/src/file_diff/highlighting/opening.rs) finds the lines to
read first, without parsing anything:

- The `<script>`, `<style>` or `<?php` tag of a file that begins as markup.
- The lines the window is nested in by indentation, such as the class and the method. When one
  of them continues a construct, as `): Promise<void> {` or a closing tag does, the line that
  began it comes too.
- The line that opened the template string, docstring or block comment the window starts inside
  of. One pass over the file finds these, about 1 ms for 90,000 lines on an M5 Pro. Text inside
  a string or comment never counts as nesting.

Without them a window that starts inside a class fails in a way that spreads. The TypeScript
grammar reads `): Promise<boolean> {` outside a class as the start of an object literal, so
whole methods lose their colours until something resets the state.

Measured on 2026-12-22 against a full parse from line 1, over 8-line hunks sampled from local
repositories, the Go and Python standard libraries, npm packages and the macOS SDK headers.
The first column had the tag of a markup file but none of the other lines. Each cell is the
share of hunks with at least one wrong line:

| Files | Hunks | 250 lines, tag only | 250 lines | 150 lines | 100 lines |
|---|---|---|---|---|---|
| TypeScript, TSX | 925 | 0.22% | 0 | 0 | 0 |
| JavaScript | 730 | 0.27% | 0 | 0 | 0 |
| JSX | 640 | 1.56% | 0.94% | 1.25% | 1.72% |
| Python | 1,065 | 2.63% | 0 | 0.09% | 0 |
| Go | 1,205 | 0.33% | 0.17% | 0.25% | 0.33% |
| Vue, HTML | 540 | 0 | 0 | 0 | 0 |
| Svelte | 125 | 0 | 0 | 1.60% | 2.40% |
| C and Objective-C headers | 505 | 1.78% | 1.58% | 3.96% | 6.73% |

The JSX sample is mostly TSX files read with the JSX grammar. The two Svelte hunks at 150 lines
are places where the full parse is the wrong one. Headers are the real cost of a shorter window:
`#if`, `extern "C"` and `@protocol` nest without indenting, so only the lookback carries their
state. 150 was chosen because every other language stays at or below the first column with it,
while the samples parse about a fifth fewer lines.

A difference is wrong colours, never a crash and never wrong content. What still goes wrong is
a construct that neither indents its contents nor uses one of the markers `opening.rs` knows, a
multi-line string in plain double quotes for one, and a construct opened more than 150 lines up.

## The cost model, in line-parses

A side's needed lines fall into clusters: a needed line more than 151 lines below the previous
one starts a new cluster. Each cluster parses one window, from 150 lines above its first line,
at `max(1, first - 150)`, down to its last line, with a fresh highlighter. Lines parsed per
side is the sum of the window lengths, plus a few opening lines each, and the lines between two
windows are never parsed. So the first line of a cluster takes its colours from its own opening
lines and lookback, at the fidelity measured above, rather than from a parse that ran down from
the cluster above it.

**Cost follows clusters, not depth or distance.** A narrow hunk below line 151 costs its span
plus 150 lines wherever it sits, and one nearer the top costs less, because the top of the file
cuts its lookback short. A file whose hunks sit at line 3 and line 40,000 parses two short
windows, about 160 lines per side with their context, and is highlighted. Every separate cluster
below line 151 adds at least 151 lines, so about 33 well-separated narrow hunks reach the
cap by themselves. Cost grows past that only with a cluster's own span: one wide hunk, hunks
closer together than the lookback, an added file, or full-file view.

Parsing one window from a side's first needed line to its last was rejected. Two narrow hunks
far apart then cost the whole distance between them: a 4,800-line TypeScript file with edits at
lines 1 and 4,300 spent 223 ms in the diff command, against 2 to 6 ms for the same shape as
plain text. [The performance record](../interaction-performance.md#opening-a-file-costs-what-its-highlighting-costs)
has both ways compared.

Nothing is kept between two reads of a diff, so a save parses both sides' windows again.

Three consequences follow:

1. **A save costs both sides' windows.** That is a few hundred lines for narrow hunks, and the
   whole file twice for one cluster that runs from near the top to deep in it, such as a rewrite
   spanning the file.
2. **Full-file view parses the whole new side on every save.** `apply_request_options` sets
   `context_lines` to 100,000 when `show_full_file` is set, so every line becomes a Context line
   with a line number, and Context lines take their tokens from the new side. The new side's
   needed set is 1..N and its one window is the whole file. The old side needs only its deleted
   lines, so its windows stay short. A save therefore costs one whole-file parse plus about 150
   lines per cluster of deletions, far more than hunk mode. The view mode is saved, so a user who
   stays in full-file view pays it on every save.
3. **Highlighting depends on the view mode for files over the cap.** A tracked file over 5,000
   lines with narrow hunks is highlighted in hunk mode. In full-file view its new-side and
   Context lines are unhighlighted, because the new side needs every line, while its deleted
   lines stay highlighted when their windows fit under the cap.

**The windows of one file are parsed at the same time**, both sides' together, on up to four
threads ([`parallel.rs`](../../src-tauri/src/parallel.rs)). Each has a highlighter of its own,
so the colours do not depend on it. Over 12,466 file diffs from 1,200 commits of three
TypeScript repositories, opened in both view modes on an M5 Pro, the 99th percentile fell from
100 to 77 ms and the slowest from 375 to 241 ms. A long window is the limit: it is one
sequential parse. Cutting it into pieces that each start with their own lookback would be
faster and was rejected, because a piece that starts inside a long template string colours
everything after it inside out, where a full-file view is exact today.

## Measured costs

From `src-tauri/benches/bench_commands/large_file.rs`, on a 3,002-line TypeScript file on an M5
Pro. Benchmarks on this path are load-sensitive, so check that `uptime` reads below 4 before
trusting a run.

| Case | Time | What it is |
|---|---|---|
| `early_change` | 1.3 ms | One changed line near the top |
| `late_change` | 5.4 ms | The same one-line change near the bottom |
| `edit_save_loop` | 5.5 ms | A late change rewritten every iteration, as a save does |

`late_change` and `edit_save_loop` agree, because a narrow hunk below the lookback costs the same
wherever it sits. `edit_save_wide_span`, with hunks at both ends of the file, costs about what one
late hunk does.

A cache of colored lines was tried and is not worth its code. It answered a repeated view of one
diff in 0.8 ms, a difference nobody sees, and needed its own warming.

### Current-source reuse

The current-file view has a different cost: a measured reopen of unchanged full source spent
32–99 ms in its native command, almost entirely in highlighting. It therefore keeps one
app-owned result for the last current-source view. A request first passes through
`read_tracked_working_tree_file`, including its index and no-symlink checks, and then matches the
exact file path and raw text bytes. An edit or a different path builds a new result. A binary
read clears the text entry and returns the binary view. A failed secure read returns its error
without consulting the entry.

The result is built outside the cache lock and only retained when the approximate owned
allocation is at most 2 MiB. That accounting includes the input bytes, the output's nested
vectors and strings, and their capacities. Larger files still open, without retention. This
does not change the ordinary diff enrichment path or the 5,000-line parsing guard.

An optimized native comparison on the M5 Pro opened three current source files twice, in
two runs per build with background fetch disabled. Repeat `open_current_file` IPC latency
fell from 40–115 ms to 4–7 ms. The reuse helper took about 0.5 ms and did no enrichment on
a hit; command response cloning and serialization remain included in IPC latency. A miss
still builds and enriches the source. These observations cover that bounded workflow, not
overall application CPU or responsiveness.

### Where the time goes inside one parse

Measured separately on the same fixture, splitting a cold highlight into its halves:

| Case | Time |
|---|---|
| `ParseState::parse_line` + `ScopeStack::apply` only | 60.086 ms |
| syntect's full `HighlightLines` | 62.086 ms |
| Our shipped path, including `SyntaxToken` building | 62.677 ms |

**Parsing is 96% of the cost. Theme matching and token building together are 4.1%.** If you
are looking for a win, it is in parsing fewer lines, not in making the work downstream of them
cheaper.

## The guards

Four bounds keep pathological input off this path. Removing any of them needs a measurement,
not an argument.

**A 5,000-line parse cap.** `MAX_SYNTAX_PARSE_LINES` in `file_diff/highlighting.rs` returns an empty
result for a side whose windows together would parse more lines than that. The bound is on
lines parsed, not on how deep the deepest one sits, which is what lets narrow hunks past line
5,000 be highlighted while a 90,000-line added file is still skipped. A side with many hunks
can reach the cap through the sum alone: forty narrow hunks a thousand lines apart parse
more than 6,000 lines and are skipped. An added file's diff is one hunk whose every line is an Add carrying a line number, so its needed set is 1..N
and its window is the whole file; full-file view reaches the same set by a different route.

**A line over 2,000 bytes is not parsed.** `highlight_line_with` in `syntax.rs` gives it no
colours and leaves the parser as the line above left it, so the lines below are coloured as if
it were not there. A long line is one minified file, one data URI or one row of generated
data, and the line cap sees each as a single line. Without this bound, a 300 KB file of one
line, changed at its end, took 0.3 s as JSON, 0.6 s as JavaScript and 1.6 s as TypeScript on
an M5 Pro, and sent the window 12 to 21 MB of colours. With it, each takes 5 to 15 ms and
sends 0.6 MB. The rest of the path needs no bound on bytes: of 318,643 source files under
5,000 lines on one machine, 5 hold more than 512 KB in lines the parser reads.

**The Markdown grammar is refused outright.** syntect's Markdown grammar catastrophically
backtracks on lines mixing bold and inline code, up to about 250 ms for a single line.
`syntax.rs` refuses to build a highlighter for it at all, by extension and by fenced-block
language token. The extension list is syntect's own, deliberately not the frontend's
rendered-view set.

**Word-level spans bound each replacement run and share a file deadline.**
[`word_spans.rs`](../../src-tauri/src/word_spans.rs) skips refinement when a delete/add
run exceeds 100,000 combined text bytes, any line exceeds 500 bytes, or the file's
500 ms refinement deadline has elapsed. The deadline is shared across hunks and
passed into line and inline diffing. Unrefined runs retain plain add/delete coloring;
the guard is not a paired-line count.

## Rejected: skipping the theme layer for undisplayed prefix lines

Walking to line 3,000 means running theme matching on the lines in between when the diff might
display forty of them. Skipping the theme layer for the lines nobody sees looks like an obvious
win, and the plan of record estimated it at about a quarter of every cold parse.

**Measured, it is 4.1%**, and that is a ceiling the change could not reach, since it saves only
on lines the window walks past. It was rejected in favour of leaving `easy::HighlightLines`
alone, on a code path whose last three defects were all state-handling bugs. Do not re-propose
it without a measurement that contradicts the table above.

## Rejected: caching parser state instead of tokens

syntect's own documentation describes snapshotting `ParseState` every thousand lines or so and
resuming from the nearest checkpoint. It does not compile here: `ParseState.stack` holds
`StateLevel.captures`, which holds an `onig::Region` wrapping raw pointers, and onig declares
`Send` for `Regex` only. Every diff command runs inside `tauri::async_runtime::spawn_blocking`,
so consecutive requests land on different pool threads. Reaching a comparable win that way
would mean a dedicated long-lived highlighting thread owning the state, with a channel protocol
and a shutdown path; the bounded window reaches it by deletion instead.
