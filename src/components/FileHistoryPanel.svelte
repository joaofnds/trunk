<script lang="ts">
import ArrowLeft from "@lucide/svelte/icons/arrow-left";
import ArrowRight from "@lucide/svelte/icons/arrow-right";
import Check from "@lucide/svelte/icons/check";
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import ChevronUp from "@lucide/svelte/icons/chevron-up";
import ChevronsUpDown from "@lucide/svelte/icons/chevrons-up-down";
import CornerUpLeft from "@lucide/svelte/icons/corner-up-left";
import GitBranch from "@lucide/svelte/icons/git-branch";
import Search from "@lucide/svelte/icons/search";
import X from "@lucide/svelte/icons/x";
import {
	type Credit,
	creditName,
	creditShort,
	eventsByCommit,
	type FollowedMatch,
	notCommitted,
	type PossibleMatch,
	type Reading,
	type SelectedCharacters,
	type StopReason,
	type TextRange,
	type TraceEvent,
} from "../lib/character-history.js";
import { copySha } from "../lib/clipboard.js";
import {
	changeEvent,
	changesMatching,
	type FileChange,
	type HistoryScope,
	type LineSpan,
	type StepHunk,
} from "../lib/file-history.js";
import type {
	FileHistoryVisit,
	PressTarget,
} from "../lib/file-history-visit.svelte.js";
import { splitFilePath } from "../lib/file-path.js";
import { displayPath, fileKey } from "../lib/file-status.js";
import { filterShortcut } from "../lib/filter-shortcut.js";
import { refusalDetail, uncommittedLabel } from "../lib/line-author.js";
import {
	type MenuItem as NativeMenuItem,
	nativeMenu,
} from "../lib/native-menu.js";
import { currentMinute } from "../lib/now.svelte.js";
import { createPathFilter } from "../lib/path-filter.js";
import { exactLabel, relativeLabel } from "../lib/relative-time.js";
import type { RevisionFile } from "../lib/types.js";
import Button from "../lib/ui/Button.svelte";
import LinkButton from "../lib/ui/LinkButton.svelte";
import Row from "../lib/ui/Row.svelte";
import StatusLine from "../lib/ui/StatusLine.svelte";
import Tab from "../lib/ui/Tab.svelte";
import TabStrip from "../lib/ui/TabStrip.svelte";
import Avatar from "./Avatar.svelte";
import FilePathLabel from "./FilePathLabel.svelte";
import FindPalette from "./FindPalette.svelte";

interface Props {
	visit: FileHistoryVisit;
	/** Shows a version's commit in the graph, where a graph can show it. */
	onshowcommit?: (commit: string) => void;
}

let { visit, onshowcommit }: Props = $props();
const uid = $props.id();

/** What a history follows: a whole file, a run of its lines, or text selected
 *  on one of them. */
type Followed = "file" | "lines" | "characters";

/** What the pane names a history for: a file, a block of its lines, or text
 *  on one of them. */
interface Named {
	readonly path: string;
	readonly lines?: LineSpan;
	readonly characters?: SelectedCharacters;
}

/** How the pane names the history and says how its reading stands. */
const WORDS: Record<
	Followed,
	{ title: string; reading: string; nothing: string; uncommitted: string }
> = {
	file: {
		title: "File history",
		reading: "Reading the file's history…",
		nothing: "No commit changed this file.",
		uncommitted: "Never committed. No commit holds this file yet.",
	},
	lines: {
		title: "Line history",
		reading: "Reading the lines' history…",
		nothing: "No commit changed these lines.",
		uncommitted: "No commit holds these lines yet.",
	},
	characters: {
		title: "Character history",
		reading: "Reading the characters' history…",
		nothing: "No commit holds these characters yet.",
		uncommitted: "No commit holds these characters yet.",
	},
};

let list: HTMLDivElement | undefined = $state();
let finding = $state(false);
let choosingFile = $state(false);

/** What the history follows: the history listed, or else what the reader
 *  pressed, as the side they pressed it on shows it. */
const followed = $derived(
	visit.file === null
		? pressedNamed(visit.pressed?.target)
		: scopeNamed(visit.file),
);
const path = $derived(followed ? displayPath(followed.path) : "");
/** The text the history follows on one line, or undefined while it follows
 *  lines or the whole file. */
const characters = $derived(followed?.characters);
/** What the reader asked the history of: what they pressed while the history
 *  lists what the press reached, which is the whole file at a start only the
 *  place between two lines reached, and otherwise what it follows. */
const asked = $derived(
	visit.pressed !== null && (visit.file === null || visit.chosenStart >= 0)
		? pressedNamed(visit.pressed.target)
		: followed,
);
/** What the listed history follows at the commit a press reached, or what the
 *  reader asked about otherwise, or undefined for a whole file's history. */
const scope = $derived.by(() => {
	const at =
		visit.pressed?.target.kind === "lines" && visit.chosenStart >= 0
			? visit.starts[visit.chosenStart]
			: undefined;
	if (at !== undefined) return startScopeNamed(at);
	const lines = asked?.lines;
	return lines === undefined ? undefined : linesNamed(lines, "Line");
});
const words = $derived(WORDS[followedBy(asked)]);
const title = $derived(words.title);
const versionsOf = $derived(versionsNamed(followed, path));
const named = $derived(splitFilePath(path));
const start = $derived(visit.file?.commit ?? "");
const startShort = $derived(start.slice(0, 7));
const filesAtStart = $derived(visit.filesAtStart);
const findFileAtStart = $derived(
	createPathFilter(
		filesAtStart?.status === "ready" ? [...filesAtStart.files] : [],
	),
);
const noFileAtStart = $derived(
	filesAtStart?.status === "failed"
		? filesAtStart.message
		: filesAtStart?.status === "ready"
			? "No file matches"
			: "Reading the files…",
);
/** What the trace met at each listed commit, while the history follows text. */
const traced = $derived(
	visit.trace === undefined ? undefined : eventsByCommit(visit.trace),
);
/** What the trace met at each change no commit holds, while the history
 *  follows text. */
const uncommittedMet = $derived(
	visit.trace === undefined ? [] : notCommitted(visit.trace),
);
/** The uncommitted changes the press passed that the staging panel leaves
 *  out. */
const unlisted = $derived(
	new Set<string>(
		visit.steps.filter((step) => step.unlisted).map((step) => step.change),
	),
);
/** The places the trace met two or more earlier texts that fit, for the reader
 *  to choose the one to follow. */
const matches = $derived(
	visit.trace?.events.filter(
		(event): event is PossibleMatch => event.kind === "possible_match",
	) ?? [],
);
/** The places the trace followed the earlier text the reader chose. */
const followedMatches = $derived(
	visit.trace?.events.filter(
		(event): event is FollowedMatch => event.kind === "followed_match",
	) ?? [],
);
const press = $derived(visit.pressed?.state);
/** Whether the history waits on a press or on a page of its changes. */
const loading = $derived(
	press?.status === "pressing" ||
		(visit.file !== null && visit.status.status === "loading"),
);
const failure = $derived(
	press?.status === "failed"
		? press.message
		: visit.file !== null && visit.status.status === "failed"
			? visit.status.message
			: null,
);
/** Why no line of the pressed file can be followed, where git refused it. */
const refusal = $derived(
	press?.status === "refused" ? refusalDetail(press.reason) : null,
);
/** Says the file has no history only once its history is read, that no
 *  commit holds what was pressed where the press reached none, and, for
 *  selected text, where the trace ended each character on what wrote it. */
const empty = $derived(
	press?.status === "pressed" && press.starts.length === 0
		? uncommitted
		: visit.file !== null &&
				visit.status.status === "ready" &&
				visit.changes.length === 0 &&
				(visit.trace?.runs.every((run) => run.origin.kind === "edit") ?? true)
			? nothing
			: undefined,
);
/** The one sentence the status says, if any. */
const told = $derived(
	failure !== null
		? failed
		: refusal !== null
			? refused
			: loading
				? reading
				: empty,
);
/** The oldest change is listed once the history is read and no page is left,
 *  and, for selected text, once the trace reached the edit that wrote each of
 *  its characters. */
const whole = $derived(
	visit.status.status === "ready" &&
		!visit.more &&
		visit.changes.length > 0 &&
		(visit.trace?.runs.every((run) => run.origin.kind === "edit") ?? true),
);
/** How many versions are listed, marked as a floor while older pages remain. */
const total = $derived(`${visit.changes.length}${visit.more ? "+" : ""}`);
const chosen = $derived(
	visit.version === null ? null : visit.changes[visit.chosen],
);
/** Whether the reader chooses among the commits a merge's lines came from. */
const choosingStart = $derived(
	visit.starts.length > 1 && visit.chosenStart >= 0,
);
/** Whether anything is listed above the versions, which then take a title of
 *  their own. */
const sectioned = $derived(
	(characters === undefined && visit.steps.length > 0) ||
		uncommittedMet.length > 0 ||
		visit.trace !== undefined ||
		matches.length > 0 ||
		followedMatches.length > 0,
);
/** Whether the status speaks with nothing listed around it. */
const alone = $derived(!sectioned && visit.changes.length === 0);
/** Names the version the reader moved to, for a screen reader, which hears
 *  nothing else when the arrows step the list. */
const news = $derived(
	chosen == null
		? ""
		: `${chosen.summary}. ${displayPath(chosen.path)}. Version ${visit.chosen + 1} of ${total}.`,
);

/** Hands the keys to the versions once they are listed, which a press does
 *  only after it answers. */
$effect(() => {
	list?.focus();
});

$effect(() => {
	if (visit.chosen < 0) return;

	list
		?.querySelector('[aria-selected="true"]')
		?.scrollIntoView({ block: "nearest" });
});

const PANEL = "history flex size-full min-h-0 flex-col bg-surface";
/** The one line that says what the history is of, how far the reader has
 *  stepped through it, and what the pane can do. */
const BAR =
	"flex min-h-bar shrink-0 items-center gap-2 py-1 pl-3 pr-1 shadow-hairline";
const TITLE = "history-title shrink-0 text-callout text-text-muted";
const SUBJECT_LINE = "flex min-w-0 flex-1 items-center gap-2";
const NAME = "history-name flex min-w-0";
const NAME_TEXT = "min-w-0 truncate text-callout font-medium text-text-strong";
const SCOPE = "shrink-0 text-small tabular-nums text-text-muted";
/** The text a character history follows, on one line however long. */
const FOLLOWED_TEXT =
	"min-w-0 truncate rounded bg-surface-chip px-1 font-mono text-small text-text-strong";
const FROM = "shrink-0 text-small text-text-muted";
const FROM_START = "history-from flex shrink-0 items-center gap-2";
const TOOLS = "flex shrink-0 items-center gap-1";
const COUNT = "shrink-0 px-1 text-small tabular-nums text-text-muted";
const RULE = "my-1 w-px self-stretch bg-border";
/** A line under the bar: where the history was followed from, or the
 *  commits a merge's lines came from. */
const BAND = "flex shrink-0 items-center gap-2 px-3 py-1 shadow-hairline";
const RETURN_SHA = "font-mono text-small text-text-muted";
const STARTS = "history-starts flex min-w-0";
const START = "flex min-w-0 items-center gap-1 px-2";
const START_NAME = "min-w-0 truncate";
const START_SHA = "shrink-0 font-mono text-small";
const SCROLL = "flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-2 py-2";
const SECTION = "flex flex-col gap-1";
const LIST = "keyed-list flex flex-col focus-visible:outline-hidden";
/** What a version changed, then who changed it and when, on the line the
 *  graph lays a commit on, so a version reads as a commit does there. */
const ENTRY = "history-entry grid min-w-0 flex-1 items-center gap-x-4 gap-y-1";
const WHO = "flex min-w-0 items-center gap-2";
const AUTHOR = "truncate text-callout text-text-muted";
const WHEN = "whitespace-nowrap text-small tabular-nums text-text-muted";
const SHA = "text-small";
const WHAT = "flex min-w-0 flex-col";
const LEAD = "flex min-w-0 items-baseline gap-2";
const SUBJECT = "min-w-0 truncate text-callout text-text";
const EVENT = "shrink-0 text-small text-text-muted";
const CODE_LEAD = "flex min-w-0 items-baseline gap-2";
const LINE_NUMBER = "shrink-0 text-small tabular-nums text-text-muted";
const EXCERPT = "min-w-0 truncate font-mono text-callout";
const MORE_WRITTEN = "shrink-0 text-small tabular-nums text-text-muted";
const REMOVED = "text-callout text-text-muted";
const SECONDARY = "truncate text-small text-text-muted";
const END = "flex justify-center py-2 text-small text-text-muted";
/** The status, inset as the rows are, and out of the layout while silent. */
const STATUS = "px-3";
/** The status with nothing listed around it, in the middle of the pane. */
const STATUS_ALONE = "flex flex-1 items-center justify-center px-3 py-6";
const SILENT = "contents";
/** Why the trace stops at a commit, in place of what the commit wrote. */
const STOPS: Record<StopReason, string> = {
	history_ends:
		"History ends here, at the edge of a shallow clone, so these characters may be older.",
	too_large: "This change is too large to compare, so the trace stops here.",
	unmatched:
		"Git's diff of this change does not hold the line, so the trace stops here.",
};
const TRACED = "flex min-w-0 flex-col";
const TRACED_LINE = "text-callout text-text wrap-anywhere";
const TEXT =
	"rounded bg-surface-chip px-1 font-mono text-small text-text-strong whitespace-pre-wrap wrap-anywhere";
const CREDITS = "flex flex-col gap-1";
const STEP = "flex min-w-0 flex-col gap-2 px-3";
const STEP_LABEL = "text-callout text-text-strong";
const HUNK = "flex min-w-0 flex-col";
const STEP_LINE =
	"overflow-hidden text-ellipsis whitespace-pre font-mono text-small";
const STEP_MORE = "text-small text-text-muted";
const STEP_NOTE = "text-callout text-text-muted";
const UNLISTED =
	"The staging panel does not list this change, because git ignores this file, skips it, or reads it as unchanged.";
/** How many of an uncommitted change's hunks, and of each hunk's lines, the
 *  pane shows, so a change that rewrote a whole file stays an excerpt above
 *  the versions. */
const EXCERPT_HUNKS = 3;
const EXCERPT_LINES = 6;

type Mark = "removed" | "added";

/** How a line a hunk took out or put in is marked, by a sign a reader sees
 *  and a word a screen reader hears, neither copied with the line, and the
 *  color, which only repeats them. */
const MARKS: Record<Mark, { sign: string; word: string; style: string }> = {
	removed: {
		sign: "−",
		word: "Removed",
		style: `${STEP_LINE} text-text-muted`,
	},
	added: { sign: "+", word: "Added", style: `${STEP_LINE} text-text` },
};
const CREDITS_TITLE = "px-3 text-small font-medium text-text-muted";
const CREDIT = "flex min-w-0 flex-1 items-baseline gap-2";
const CREDIT_BY = "min-w-0 flex-1 truncate text-callout";
/** A credit with no version to show, inset as a credit's row is. */
const CREDIT_STILL = "flex px-3 py-2";
/** Where the trace met a run it did not settle, where no commit holds it. */
const CREDIT_WHERE = "shrink-0 text-small text-text-muted";
const CREDIT_SHA = "shrink-0 font-mono text-small text-text-muted";
const MATCH = "flex flex-col gap-1 px-3";
const READINGS = "flex flex-col gap-1";
const READING = "flex min-w-0 items-center gap-2";
const FOLLOWED = "flex min-w-0 items-center gap-2 px-3";
const READ = "flex min-w-0 flex-1 flex-col";
const WHERE = "text-small text-text-muted";
const CONTEXT =
	"font-mono text-small text-text-muted whitespace-pre-wrap wrap-anywhere";
const FOUND = "min-w-0 flex-1 truncate";
const FOUND_BY = "shrink-0 text-small text-text-muted";
const FOUND_SHA = "shrink-0 font-mono text-small text-text-muted";
const SEARCHED = "min-w-0 flex-1 truncate";

/** Names a block of lines as a reader counts them, one line on its own. */
function linesNamed(span: LineSpan, word: "line" | "Line"): string {
	if (span.first === span.last) return `${word} ${span.first}`;

	return `${word}s ${span.first}–${span.last}`;
}

/** What a history lists the changes to, as the pane names it. */
function scopeNamed(scope: HistoryScope): Named {
	if (scope.pressed !== undefined)
		return { path: scope.path, characters: scope.pressed };
	return { path: scope.path, lines: scope.lines };
}

/** What `target` follows, named as the history names what it lists, at the
 *  lines the side it was pressed on shows. */
function pressedNamed(target: PressTarget | undefined): Named | null {
	if (target === undefined) return null;

	const { path } = target.shown;
	if (target.kind === "file") return { path };

	const { lines } = target.shown;
	if (target.characters === undefined) return { path, lines };

	return { path, characters: { ...target.characters, line: lines.first } };
}

/** The file's name at a commit the press reached, where a rename gave it a
 *  path other than the one pressed, or null. */
function renamedAt(start: HistoryScope): string | null {
	const pressed = visit.pressed?.target.shown.path;
	if (pressed === undefined || start.path === pressed) return null;

	return splitFilePath(displayPath(start.path)).name;
}

/** The first lines a hunk took out and put in, in order, and how many more it
 *  changed past them, counting those git left out of a long hunk. */
function excerptOf(hunk: StepHunk): {
	lines: { mark: Mark; text: string }[];
	more: number;
} {
	const lines = [
		...hunk.removed.map((text) => ({ mark: "removed" as const, text })),
		...hunk.added.map((text) => ({ mark: "added" as const, text })),
	].slice(0, EXCERPT_LINES);
	return { lines, more: hunk.oldLines + hunk.newLines - lines.length };
}

/** What a start's history follows there, as its tab names it. */
function startScopeNamed(start: HistoryScope): string {
	if (start.pressed !== undefined) return `Line ${start.pressed.line}`;
	return start.lines === undefined
		? "Whole file"
		: linesNamed(start.lines, "Line");
}

/** A start in full: the file there, what its history follows, and the commit,
 *  by its branch where one ends there. */
function startTitle(start: HistoryScope): string {
	const at = start.commit?.slice(0, 7) ?? "";
	const branch =
		start.pressed === undefined && start.branch !== undefined
			? `${start.branch} at `
			: "";
	return `${displayPath(start.path)}\n${startScopeNamed(start)} from ${branch}${at}`;
}

function counted(count: number, word: string): string {
	return `${count} ${word}${count === 1 ? "" : "s"}`;
}

function followedBy(file: Named | null): Followed {
	if (file?.characters !== undefined) return "characters";
	if (file?.lines !== undefined) return "lines";
	return "file";
}

/** Names what the history's versions are of, for a screen reader. */
function versionsNamed(file: Named | null, path: string): string {
	if (file?.characters !== undefined)
		return `“${file.characters.text.slice(file.characters.from, file.characters.to)}” on line ${file.characters.line} of ${path}`;
	if (file?.lines !== undefined)
		return `${linesNamed(file.lines, "line")} of ${path}`;
	return path;
}

/** Who a run of the selected text is credited to: what wrote it, and no one
 *  where the trace could not tell. */
function creditOf(origin: TraceEvent): string {
	if (origin.kind === "possible_match") return "Possible match";
	if (origin.kind === "stopped") return "Trace stops";
	return creditName(origin.by);
}

/** What would have written characters a comparison may have kept instead. */
function writtenBy(by: Credit): string {
	if (by.commit !== null) return "this commit";
	if (by.change === "checkout") return creditName(by);
	return "this change";
}

function written(line: string, range: TextRange): string {
	return line.slice(range.from, range.to);
}

/** A line split around `range`, its indent left out, for the range to show
 *  among the text around it. */
function around(line: string, range: TextRange): [string, string, string] {
	return [
		line.slice(0, range.from).trimStart(),
		line.slice(range.from, range.to),
		line.slice(range.to),
	];
}

/** The line a reading reads a possible match's characters from, and the
 *  range they take there. */
function readFrom(match: PossibleMatch, reading: Reading): [string, TextRange] {
	if (reading.kind === "written") return [match.line, match.characters];
	return [reading.lineText, reading];
}

/** Where a reading takes a possible match's characters from, in words. */
function readingNamed(match: PossibleMatch, reading: Reading): string {
	if (reading.kind === "written")
		return `as written in ${creditShort(match.by)}`;
	return `from line ${reading.line}, column ${reading.from + 1}`;
}

/** Where a reading takes the characters from, as a heading over its line. */
function whereNamed(match: PossibleMatch, reading: Reading): string {
	if (reading.kind === "written") return `Written in ${creditShort(match.by)}`;
	return `Line ${reading.line}, column ${reading.from + 1}`;
}

/** Follows a reading with the keys back on the versions, since the button
 *  pressed goes with the match once the history is read again. */
function followMatch(match: PossibleMatch, reading: Reading) {
	list?.focus();
	void visit.followMatch(match, reading);
}

/** Stops following a match with the keys back on the versions, since the
 *  button pressed goes with the followed match. */
function stopAt(followed: FollowedMatch) {
	list?.focus();
	void visit.stopAt(followed);
}

function described(change: FileChange): string {
	return `${change.summary}, ${change.authorName}, ${change.commit.slice(0, 7)}`;
}

/** Reads the next older page, then hands the keys back to the search, since
 *  the button they were on goes once the oldest version is read. */
async function searchOlder(focusSearch: () => void) {
	await visit.loadOlder();
	focusSearch();
}

function chose(change: FileChange) {
	finding = false;
	void visit.show(change);
}

/** Shows the version the commit an event of the trace was met at left, where
 *  a commit met it. */
function showChangeBy(event: TraceEvent) {
	const change = visit.changes.find(
		(listed) => listed.commit === event.by.commit,
	);
	if (change !== undefined) void visit.show(change);
}

function chooseAnotherFile() {
	choosingFile = true;
	void visit.listFilesAtStart();
}

function choseFile(file: RevisionFile) {
	choosingFile = false;
	void visit.chooseFile(fileKey(file));
}

function fileLabel(file: RevisionFile): string {
	const key = fileKey(file);
	if (key === visit.file?.path) return `${displayPath(key)}, current file`;

	return displayPath(key);
}

/** Reads the files again and hands the keys back to the filter, since the
 *  button they were on goes while the files are read. */
function retryFilesAtStart(focusSearch: () => void) {
	void visit.retryFilesAtStart();
	focusSearch();
}

/** What a row hides past its line: the whole subject, the exact time, and
 *  the path the file had in that change, which the row names only where a rename
 *  or a copy changed it, so the rows under a rename do not each repeat it. */
function hoverOf(change: FileChange): string {
	return `${change.summary}\n${change.authorName} · ${exactLabel(change.authorTime)}\n${displayPath(change.path)}`;
}

/** Offers a row's commit to the graph, where a graph can show it, and its SHA
 *  to the clipboard, from any row, so the reader need not choose a version to
 *  reach its commit. */
async function showMenu(event: MouseEvent, change: FileChange) {
	event.preventDefault();
	const { Menu, MenuItem } = await nativeMenu();
	const offers: Promise<NativeMenuItem>[] = [];
	if (onshowcommit !== undefined) {
		offers.push(
			MenuItem.new({
				text: "Show in graph",
				action: () => onshowcommit(change.commit),
			}),
		);
	}
	offers.push(
		MenuItem.new({
			text: "Copy SHA",
			action: () => void copySha(change.commit),
		}),
	);
	const items = await Promise.all(offers);
	try {
		const menu = await Menu.new({ items });
		try {
			await menu.popup();
		} finally {
			await menu.close();
		}
	} finally {
		await Promise.all(items.map((item) => item.close()));
	}
}

/** Steps through the versions with the up and down arrows and through the
 *  files the chosen version's commit changed with the left and right ones,
 *  shows the chosen version's commit in the graph with Enter, and leaves with
 *  Escape: to the diff from a version, and out of the history from the diff. */
function keyed(event: KeyboardEvent) {
	if (event.key === "ArrowDown") {
		event.preventDefault();
		const newest = visit.changes[0];
		if (visit.chosen < 0 && newest !== undefined) void visit.show(newest);
		else void visit.older();
	} else if (event.key === "ArrowUp") {
		event.preventDefault();
		void visit.newer();
	} else if (event.key === "ArrowRight") {
		if (visit.version === null) return;
		event.preventDefault();
		void visit.nextFile();
	} else if (event.key === "ArrowLeft") {
		if (visit.version === null) return;
		event.preventDefault();
		void visit.previousFile();
	} else if (event.key === "Enter") {
		if (chosen == null || onshowcommit === undefined) return;
		event.preventDefault();
		onshowcommit(chosen.commit);
	} else if (event.key === "Escape") {
		event.preventDefault();
		if (visit.version !== null) void visit.backToDiff();
		else visit.close();
	}
}
</script>

<!--
	A file's history, newest first, through its renames. One bar names what the
	history is of and where it starts; a merge whose lines came from both sides
	adds a strip to choose the side. Each version reads across one row: who
	wrote it and when, what it changed, and its SHA, which copies itself, so
	copying it leaves the version alone. A press on a row shows the file as that
	change left it, the arrows step to the next version either way, and Back and
	Forward, shown once there is somewhere to go, retrace the versions read.
-->
<section
	aria-label={title}
	class={PANEL}
	use:filterShortcut={() => (finding = visit.file !== null)}
>
	<div class={BAR}>
		<span class={TITLE}>{title}</span>
		<span class={SUBJECT_LINE}>
			<span class={NAME}
				>{#if visit.file?.commit !== undefined}
					<Button
						size="sm"
						variant="ghost"
						aria-haspopup="dialog"
						aria-label="{named.name}, choose another file at {startShort}"
						tooltip={`${path}\nChoose another file at ${startShort}`}
						onclick={chooseAnotherFile}
						><span class={NAME_TEXT}>{named.name}</span>
						<ChevronsUpDown
							size={14}
							class="shrink-0"
							aria-hidden="true"
						/></Button
					>
				{:else}
					<span class={NAME_TEXT} title={path}>{named.name}</span>
				{/if}</span
			>
			{#if characters !== undefined}
				<span class={SCOPE}>Line {characters.line}</span>
				<span class={FOLLOWED_TEXT}
					>{written(characters.text, characters)}</span
				>
			{:else if scope !== undefined}
				<span class={SCOPE}>{scope}</span>
			{/if}
			{#if start !== "" && !choosingStart}
				<span class={FROM_START}
					><span class={FROM}>From</span>
					{@render startSha()}</span
				>
			{/if}
		</span>
		<span class={TOOLS}>
			<!-- Left of the count, so appearing never moves the arrows from under
				the pointer that just pressed one. -->
			{#if visit.canGoBack || visit.canGoForward}
				<Button
					icon
					size="sm"
					variant="ghost"
					aria-label="Back"
					tooltip="Back"
					disabled={!visit.canGoBack}
					onclick={() => void visit.back()}
					><ArrowLeft size={14} aria-hidden="true" /></Button
				>
				<Button
					icon
					size="sm"
					variant="ghost"
					aria-label="Forward"
					tooltip="Forward"
					disabled={!visit.canGoForward}
					onclick={() => void visit.forward()}
					><ArrowRight size={14} aria-hidden="true" /></Button
				>
				<span class={RULE} aria-hidden="true"></span>
			{/if}
			{#if chosen != null}
				<span class={COUNT}
					><span aria-hidden="true">{visit.chosen + 1} / {total}</span
					><span class="sr-only"
						>Version {visit.chosen + 1} of {total}</span
					></span
				>
				<Button
					icon
					size="sm"
					variant="ghost"
					aria-label="Newer version"
					tooltip="Newer version"
					disabled={!visit.canStepNewer}
					onclick={() => void visit.newer()}
					><ChevronUp size={14} aria-hidden="true" /></Button
				>
				<Button
					icon
					size="sm"
					variant="ghost"
					aria-label="Older version"
					tooltip="Older version"
					disabled={!visit.canStepOlder}
					onclick={() => void visit.older()}
					><ChevronDown size={14} aria-hidden="true" /></Button
				>
			{:else if visit.changes.length > 0}
				<span class={COUNT}
					>{total} {total === "1" ? "version" : "versions"}</span
				>
			{/if}
			<span class={RULE} aria-hidden="true"></span>
			<Button
				icon
				size="sm"
				variant="ghost"
				aria-label="Find a version"
				aria-haspopup="dialog"
				aria-keyshortcuts="/"
				tooltip="Find a version (/)"
				disabled={visit.file === null}
				onclick={() => (finding = true)}
				><Search size={14} aria-hidden="true" /></Button
			>
			<Button
				icon
				size="sm"
				variant="ghost"
				aria-label="Close {title.toLowerCase()}"
				tooltip="Close {title.toLowerCase()}"
				onclick={() => visit.close()}
				><X size={14} aria-hidden="true" /></Button
			>
		</span>
	</div>
	{#if visit.followedFrom}
		{@const from = displayPath(visit.followedFrom.path)}
		{@const sha = visit.followedFrom.commit.slice(0, 7)}
		<div class={BAND}>
			<Button
				size="sm"
				variant="ghost"
				tooltip="Return to {from} at {sha}"
				onclick={() => void visit.backToFollowedFrom()}
			>
				<CornerUpLeft size={14} aria-hidden="true" />
				Back to {splitFilePath(from).name}
				<span class={RETURN_SHA}>{sha}</span>
			</Button>
		</div>
	{/if}
	{#if choosingStart}
		<div class={BAND}>
			<span class={FROM}>From</span>
			<span class={STARTS}>
				<TabStrip aria-label="Where the history starts">
					{#each visit.starts as from, at (at)}
						{@const renamed = renamedAt(from)}
						{@const short = from.commit?.slice(0, 7)}
						{@const branch =
							from.pressed === undefined ? from.branch : undefined}
						<Tab
							selected={at === visit.chosenStart}
							title={startTitle(from)}
							onclick={() => void visit.chooseStart(at)}
							><span class={START}
								>{#if branch !== undefined}
									<GitBranch size={12} class="shrink-0" aria-hidden="true" />
									<span class={START_NAME}>{branch}</span>
								{:else}
									<span class={START_SHA}>{short}</span>
								{/if}
								{#if renamed !== null}
									<span class={START_NAME}>{renamed}</span>
								{/if}</span
							></Tab
						>
					{/each}
				</TabStrip></span
			>
			{@render startSha()}
		</div>
	{/if}
	<div class={SCROLL}>
		{#if characters === undefined && visit.steps.length > 0}
			<div class={SECTION}>
				<span id="{uid}-steps" class={CREDITS_TITLE}>Not committed</span>
				<ul aria-labelledby="{uid}-steps" class={CREDITS}>
					{#each visit.steps as step, at (at)}
						{@const hunks = step.hunks.slice(0, EXCERPT_HUNKS)}
						{@const moreHunks = step.hunkCount - hunks.length}
						<li class={STEP}>
							<span class={STEP_LABEL}
								>{uncommittedLabel({
									commit: null,
									change: step.change,
								})}</span
							>
							{#if step.unlisted}
								<span data-testid="unlisted-step" class={STEP_NOTE}
									>{UNLISTED}</span
								>
							{/if}
							{#each hunks as hunk, place (place)}
								{@const excerpt = excerptOf(hunk)}
								<span class={HUNK}>
									{#each excerpt.lines as line, row (row)}
										{@const mark = MARKS[line.mark]}
										<span class={mark.style} title={line.text}
											><span class="select-none" aria-hidden="true"
												>{mark.sign}</span
											><span class="sr-only select-none">{mark.word}</span>
											{" "}{line.text}</span
										>
									{/each}
									{#if excerpt.more > 0}
										<span class={STEP_MORE}
											>and {counted(excerpt.more, "more line")}</span
										>
									{/if}
								</span>
							{/each}
							{#if moreHunks > 0}
								<span class={STEP_MORE}
									>and {counted(moreHunks, "more hunk")}</span
								>
							{/if}
						</li>
					{/each}
				</ul>
			</div>
		{/if}
		{#if uncommittedMet.length > 0}
			<div class={SECTION}>
				<span id="{uid}-met" class={CREDITS_TITLE}>Not committed</span>
				<ul aria-labelledby="{uid}-met" class={CREDITS}>
					{#each uncommittedMet as credit (credit.by.change)}
						<li class={STEP}>
							<span class={STEP_LABEL}>{creditName(credit.by)}</span>
							{#if unlisted.has(credit.by.change)}
								<span data-testid="unlisted-step" class={STEP_NOTE}
									>{UNLISTED}</span
								>
							{/if}
							<span class={TRACED}>
								{#each credit.events as met, at (at)}
									{@render metAt(met)}
								{/each}
							</span>
						</li>
					{/each}
				</ul>
			</div>
		{/if}
		{#if visit.trace !== undefined}
			<div class={SECTION}>
				<span id="{uid}-credits" class={CREDITS_TITLE}>Last changed by</span>
				<ul aria-labelledby="{uid}-credits" class={CREDITS}>
					{#each visit.trace.runs as run, at (at)}
						{#if run.origin.by.commit === null}
							<li class={CREDIT_STILL}>
								<span class={CREDIT}
									><span data-testid="credit-text" class={["min-w-0", TEXT]}
										>{run.text}</span
									>
									<span data-testid="credit-by" class={CREDIT_BY}
										>{creditOf(run.origin)}</span
									>
									{#if run.origin.kind === "possible_match" ||
										run.origin.kind === "stopped"}
										<span class={CREDIT_WHERE}
											>{creditName(run.origin.by)}</span
										>
									{/if}</span
								>
							</li>
						{:else}
							<li
								><Row variant="entry" onclick={() => showChangeBy(run.origin)}
									><span class={CREDIT}
										><span data-testid="credit-text" class={["min-w-0", TEXT]}
											>{run.text}</span
										>
										<span data-testid="credit-by" class={CREDIT_BY}
											>{creditOf(run.origin)}</span
										>
										<span data-testid="credit-sha" class={CREDIT_SHA}
											>{creditShort(run.origin.by)}</span
										></span
									></Row
								></li
							>
						{/if}
					{/each}
				</ul>
			</div>
		{/if}
		{#if matches.length > 0}
			<div class={SECTION}>
				<span id="{uid}-matches" class={CREDITS_TITLE}>Possible matches</span>
				<ul aria-labelledby="{uid}-matches" class={CREDITS}>
					{#each matches as match, at (at)}
						{@const text = written(match.line, match.characters)}
						<li class={MATCH}>
							<span class={TRACED_LINE}
								><span class={TEXT}>{text}</span> in
								<span class={CREDIT_SHA}>{creditShort(match.by)}</span></span
							>
							<ul class={READINGS}>
								{#each match.readings as reading, at (at)}
									{@const [line, range] = readFrom(match, reading)}
									{@const [before, inside, after] = around(line, range)}
									<li class={READING}>
										<span class={READ}>
											<span class={WHERE}>{whereNamed(match, reading)}</span>
											<span class={CONTEXT}
												><span>{before}</span><span class={TEXT}>{inside}</span
												><span>{after}</span></span
											>
										</span>
										<Button
											size="xs"
											aria-label="Follow this match: {text} {readingNamed(
												match,
												reading,
											)}"
											onclick={() => followMatch(match, reading)}
											>Follow this match</Button
										>
									</li>
								{/each}
							</ul>
						</li>
					{/each}
				</ul>
			</div>
		{/if}
		{#if followedMatches.length > 0}
			<div class={SECTION}>
				<span id="{uid}-followed" class={CREDITS_TITLE}>Followed matches</span>
				<ul aria-labelledby="{uid}-followed" class={CREDITS}>
					{#each followedMatches as followed, at (at)}
						{@const text = written(followed.line, followed.characters)}
						{@const where = readingNamed(
							followed.choice.match,
							followed.choice.reading,
						)}
						<li class={FOLLOWED}>
							<span class={[READ, TRACED_LINE]}
								><span
									><span class={TEXT}>{text}</span> in
									<span class={CREDIT_SHA}>{creditShort(followed.by)}</span>
									{where}</span
								></span
							>
							<Button
								size="xs"
								aria-label="Stop here: {text} {where}"
								onclick={() => stopAt(followed)}
								>Stop here</Button
							>
						</li>
					{/each}
				</ul>
			</div>
		{/if}
		{#if visit.file !== null}
			<div class={SECTION}>
				{#if sectioned && visit.changes.length > 0}
					<span class={CREDITS_TITLE} aria-hidden="true">Versions</span>
				{/if}
				<div
					bind:this={list}
					role="listbox"
					tabindex="0"
					aria-label="Versions of {versionsOf}"
					class={LIST}
					onkeydown={keyed}
				>
					{#each visit.changes as change, at (change.commit)}
						{@const short = change.commit.slice(0, 7)}
						<Row
							variant="entry"
							role="option"
							tabindex={-1}
							reveal="always"
							selected={at === visit.chosen}
							title={hoverOf(change)}
							onfocus={() => list?.focus()}
							onclick={() => void visit.show(change)}
							ondblclick={() => onshowcommit?.(change.commit)}
							oncontextmenu={(e: MouseEvent) => void showMenu(e, change)}
							><span class={ENTRY}
								>{@render what(change)}<span class="sr-only">{", "}</span
								><span class={WHO}
									><Avatar name={change.authorName} size={16} />
									<span data-testid="file-change-author" class={AUTHOR}
										>{change.authorName}</span
									></span
								><span class="sr-only">{", "}</span>
								<time
									class={WHEN}
									datetime={new Date(change.authorTime * 1000).toISOString()}
									>{relativeLabel(change.authorTime, currentMinute())}</time
								></span
							>
							{#snippet actions()}
								<span class={SHA}
									><LinkButton
										mono
										tone="muted"
										tabindex={-1}
										title="Copy SHA"
										aria-label="Copy SHA {short}"
										onclick={() => void copySha(change.commit)}
										>{short}</LinkButton
									></span
								>
							{/snippet}
						</Row>
					{/each}
				</div>
			</div>
		{/if}
		{#if visit.more}
			<span class="flex justify-center py-2">
				<Button size="sm" busy={loading} onclick={() => void visit.loadOlder()}
					>Show older changes</Button
				>
			</span>
		{:else if whole}
			<span class={END}>Beginning of {title.toLowerCase()}</span>
		{/if}
		<div class={told ? (alone ? STATUS_ALONE : STATUS) : SILENT}>
			<StatusLine
				tone={failure !== null || refusal !== null
					? "fault"
					: loading
						? "busy"
						: undefined}
				children={told}
				action={failure !== null ? retry : undefined}
			/>
		</div>
	</div>
	<span class="sr-only" aria-live="polite">{news}</span>
</section>

{#if finding}
	<FindPalette
		title="Find a version of {named.name}"
		label="Search subjects, authors or SHA"
		placeholder="Search subjects, authors or SHA…"
		listLabel="Matching versions"
		find={(query) => changesMatching(query, visit.changes)}
		keyOf={(change) => change.commit}
		empty={visit.more ? "No version read so far matches" : "No version matches"}
		rowLabel={described}
		footer={visit.more ? olderVersions : undefined}
		onchoose={chose}
		oncancel={() => (finding = false)}
	>
		{#snippet row(change)}
			<span class={FOUND}>{change.summary}</span>
			<span class={FOUND_BY}>{change.authorName}</span>
			<span class={FOUND_SHA}>{change.commit.slice(0, 7)}</span>
		{/snippet}
	</FindPalette>
{/if}

{#snippet olderVersions(focusSearch: () => void)}
	<span class={SEARCHED} role="status"
		>{failure ?? `Searched the ${visit.changes.length} newest versions`}</span
	>
	<Button size="sm" busy={loading} onclick={() => void searchOlder(focusSearch)}
		>Search older versions</Button
	>
{/snippet}

{#if choosingFile}
	<FindPalette
		title="File history from {startShort}"
		label="Filter files by name or path"
		placeholder="Filter files by name or path…"
		listLabel="Files at {startShort}"
		find={findFileAtStart}
		keyOf={fileKey}
		empty={noFileAtStart}
		rowLabel={fileLabel}
		footer={filesAtStart?.status === "failed" ? retryFiles : undefined}
		onchoose={choseFile}
		oncancel={() => (choosingFile = false)}
	>
		{#snippet row(file)}
			<FilePathLabel path={file.path} match={file.match} />
			{#if fileKey(file) === visit.file?.path}
				<Check size={14} class="ml-auto shrink-0" aria-hidden="true" />
			{/if}
		{/snippet}
	</FindPalette>
{/if}

{#snippet retryFiles(focusSearch: () => void)}
	<Button size="sm" onclick={() => retryFilesAtStart(focusSearch)}
		>Retry</Button
	>
{/snippet}

{#snippet startSha()}
	<span class={SHA}
		><LinkButton
			mono
			tone="muted"
			title="Copy SHA"
			aria-label="Copy SHA {startShort}, where the history starts"
			onclick={() => void copySha(start)}
			>{startShort}</LinkButton
		></span
	>
{/snippet}

<!-- What a version changed: a file's subject, the first of the lines it
	wrote, or what the trace met there, with the rest of it under that. -->
{#snippet what(change: FileChange)}
	{@const event = changeEvent(change.change)}
	{@const wrote = change.lines?.filter((line) => line.written) ?? []}
	<span class={WHAT}>
		{#if traced !== undefined}
			<span class={TRACED}>
				{#each traced.get(change.commit) ?? [] as met, at (at)}
					{@render metAt(met)}
				{/each}
			</span>
			{@render subject(change, event)}
		{:else if change.lines !== null && change.lines.length > 0}
			{#if wrote.length > 0}
				<span class={CODE_LEAD}
					><span class="sr-only">{"Line "}</span
					><span class={LINE_NUMBER}>{wrote[0].number}</span
					><span class="sr-only">{": "}</span
					><span class={EXCERPT}>{wrote[0].text}</span>
					{#if wrote.length > 1}
						<span class={MORE_WRITTEN} aria-hidden="true"
							>+{wrote.length - 1}</span
						><span class="sr-only"
							>and {counted(wrote.length - 1, "more line")}</span
						>
					{/if}</span
				>
			{:else}
				<span class={REMOVED}>Removed lines</span>
			{/if}
			{@render subject(change, event)}
		{:else}
			<span class={LEAD}
				><span data-testid="file-change-summary" class={SUBJECT}
					>{change.summary}</span
				>
				{#if event !== null}
					<span data-testid="file-change-event" class={EVENT}>{event}</span>
				{/if}</span
			>
		{/if}
	</span>
{/snippet}

<!-- A version's subject under what it changed, after the event that changed
	the file there, such as Added or Renamed. -->
{#snippet subject(change: FileChange, event: string | null)}
	<span class={SECONDARY}
		>{#if event !== null}
			<span data-testid="file-change-event">{event}</span
			><span aria-hidden="true">{" · "}</span>
		{/if}<span data-testid="file-change-summary">{change.summary}</span></span
	>
{/snippet}

{#snippet failed()}
	{failure}
{/snippet}

{#snippet reading()}
	{words.reading}
{/snippet}

{#snippet nothing()}
	{words.nothing}
{/snippet}

{#snippet uncommitted()}
	{words.uncommitted}
{/snippet}

{#snippet refused()}
	{refusal}
{/snippet}

<!-- What the trace met at one commit, in place of the line it wrote. -->
{#snippet metAt(met: TraceEvent)}
	{#if met.kind === "edit"}
		{#each met.changes as edit, at (at)}
			{#if edit.earlier === null}
				<span class={TRACED_LINE}
					>Wrote
					<span class={TEXT}>{written(met.line, edit.wrote)}</span></span
				>
			{:else if edit.wrote.from === edit.wrote.to}
				<span class={TRACED_LINE}
					>Removed
					<span class={TEXT}>{edit.earlier.text}</span></span
				>
			{:else}
				<span class={TRACED_LINE}
					><span class={TEXT}>{written(met.line, edit.wrote)}</span>
					replaced
					<span class={TEXT}>{edit.earlier.text}</span></span
				>
			{/if}
		{/each}
	{:else if met.kind === "possible_match"}
		<span class={TRACED_LINE}
			>Possible match for
			<span class={TEXT}>{written(met.line, met.characters)}</span>:
			{#each met.readings as reading, at (at)}
				{#if at > 0}
					;
				{/if}
				{#if reading.kind === "earlier"}
					<span class={TEXT}>{written(reading.lineText, reading)}</span>
					on line {reading.line}, column {reading.from + 1}
				{:else}
					written by {writtenBy(met.by)}
				{/if}
			{/each}</span
		>
	{:else if met.kind === "followed_match"}
		<span class={TRACED_LINE}
			>Followed
			<span class={TEXT}>{written(met.line, met.characters)}</span>
			{readingNamed(met.choice.match, met.choice.reading)}</span
		>
	{:else}
		<span class={TRACED_LINE}>{STOPS[met.reason]}</span>
	{/if}
{/snippet}

{#snippet retry()}
	<Button size="sm" onclick={() => void visit.retry()}>Retry</Button>
{/snippet}

<style>
.history {
	container: file-history / inline-size;
}

/* Without this the Button's shrink-0 pushes the scope and the tools out of
   the bar on a long name. */
.history-name > :global(button) {
	min-width: 0;
	flex-shrink: 1;
}

/* What each version changed takes the width, and who and when keep columns
   of their own at its end, so they line up down the list as the graph's do. */
.history-entry {
	grid-template-columns: minmax(0, 1fr) minmax(0, 16ch) 11ch;
}

/* The tabs of a merge's starts end in an ellipsis before the strip runs
   past the band. */
.history-starts > :global([role="tablist"]) {
	min-width: 0;
	flex-shrink: 1;
}

/* A narrow dock has no room for three columns, so what a version changed
   takes the whole first line and who and when sit under it, as a narrow
   commit list lays them. */
@container file-history (max-width: 480px) {
	.history-title,
	.history-from {
		display: none;
	}
	.history-entry {
		grid-template-columns: minmax(0, 1fr) auto;
	}
	.history-entry > :first-child {
		grid-column: 1 / -1;
	}
}
</style>
