<script lang="ts">
import ArrowLeft from "@lucide/svelte/icons/arrow-left";
import ArrowRight from "@lucide/svelte/icons/arrow-right";
import Check from "@lucide/svelte/icons/check";
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import ChevronUp from "@lucide/svelte/icons/chevron-up";
import ChevronsUpDown from "@lucide/svelte/icons/chevrons-up-down";
import CornerUpLeft from "@lucide/svelte/icons/corner-up-left";
import History from "@lucide/svelte/icons/history";
import Search from "@lucide/svelte/icons/search";
import X from "@lucide/svelte/icons/x";
import { onMount } from "svelte";
import { copySha } from "../lib/clipboard.js";
import {
	changeEvent,
	changesMatching,
	type FileChange,
	type LineSpan,
} from "../lib/file-history.js";
import type { FileHistoryVisit } from "../lib/file-history-visit.svelte.js";
import { splitFilePath } from "../lib/file-path.js";
import { displayPath, fileKey } from "../lib/file-status.js";
import { filterShortcut } from "../lib/filter-shortcut.js";
import { nativeMenu } from "../lib/native-menu.js";
import { currentMinute } from "../lib/now.svelte.js";
import { createPathFilter } from "../lib/path-filter.js";
import { exactLabel, relativeLabel } from "../lib/relative-time.js";
import type { RevisionFile } from "../lib/types.js";
import Badge from "../lib/ui/Badge.svelte";
import Button from "../lib/ui/Button.svelte";
import Row from "../lib/ui/Row.svelte";
import StatusLine from "../lib/ui/StatusLine.svelte";
import Avatar from "./Avatar.svelte";
import FilePathLabel from "./FilePathLabel.svelte";
import FindPalette from "./FindPalette.svelte";

interface Props {
	visit: FileHistoryVisit;
	/** Shows a version's commit in the graph. */
	onshowcommit: (commit: string) => void;
}

let { visit, onshowcommit }: Props = $props();

let list: HTMLDivElement | undefined = $state();
let finding = $state(false);
let choosingFile = $state(false);

const path = $derived(visit.file ? displayPath(visit.file.path) : "");
/** The lines the history follows, or undefined while it lists the whole file. */
const span = $derived(visit.file?.lines);
const title = $derived(span === undefined ? "File history" : "Line history");
const versionsOf = $derived(
	span === undefined ? path : `${linesNamed(span, "line")} of ${path}`,
);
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
const loading = $derived(visit.status.status === "loading");
const failure = $derived(
	visit.status.status === "failed" ? visit.status.message : null,
);
/** Says the file has no history only once its history is read. */
const empty = $derived(
	visit.status.status === "ready" && visit.changes.length === 0
		? nothing
		: undefined,
);
/** The oldest change is listed once the history is read and no page is left. */
const whole = $derived(
	visit.status.status === "ready" && !visit.more && visit.changes.length > 0,
);
/** How many versions are listed, marked as a floor while older pages remain. */
const total = $derived(`${visit.changes.length}${visit.more ? "+" : ""}`);
const chosen = $derived(
	visit.version === null ? null : visit.changes[visit.chosen],
);
/** Names the version the reader moved to, for a screen reader, which hears
 *  nothing else when the arrows step the list. */
const news = $derived(
	chosen == null
		? ""
		: `${chosen.summary}. ${displayPath(chosen.path)}. Version ${visit.chosen + 1} of ${total}.`,
);

onMount(() => list?.focus());

$effect(() => {
	if (visit.chosen < 0) return;

	list
		?.querySelector('[aria-selected="true"]')
		?.scrollIntoView({ block: "nearest" });
});

const PANEL = "history flex size-full min-h-0 flex-col bg-surface";
const LAYOUT = "history-layout flex min-h-0 flex-1 flex-col";
const BAR =
	"history-bar min-h-bar shadow-hairline py-1 px-1 flex items-center gap-1 shrink-0";
const TITLE =
	"flex flex-1 min-w-0 items-center gap-2 px-2 text-callout font-medium";
const BAND =
	"history-band shrink-0 flex flex-col gap-1 px-3 py-2 shadow-hairline";
const BAND_LINE = "flex min-w-0 items-center gap-1";
const NAME = "history-name flex min-w-0 flex-1";
const NAME_TEXT = "min-w-0 truncate text-callout font-medium text-text-strong";
const COUNT = "shrink-0 px-1 text-small tabular-nums text-text-muted";
const DIRECTORY =
	"history-directory min-w-0 flex-1 truncate pl-2 font-mono text-small text-text-muted";
const RETURN_SHA = "history-return-sha font-mono text-small text-text-muted";
const SCROLL =
	"history-scroll min-h-0 flex-1 overflow-y-auto px-2 py-2 flex flex-col gap-2";
const LIST = "keyed-list flex flex-col gap-1 focus-visible:outline-hidden";
const ENTRY = "history-entry flex min-w-0 flex-1 items-start gap-2";
const LINES = "history-lines flex min-w-0 flex-col gap-1";
const EXCERPT = "history-excerpt truncate font-mono text-small text-text";
const REMOVED = "history-excerpt text-small text-text-muted";
const SPAN = "shrink-0 text-small tabular-nums text-text-muted";
const SUBJECT = "history-subject text-callout line-clamp-2 wrap-anywhere";
const EVENT = "history-event text-small text-text wrap-anywhere";
const META = "history-meta truncate text-small text-text-muted";
const END = "flex justify-center text-small text-text-muted";
const RULE = "w-px self-stretch bg-border";
const FOUND = "min-w-0 flex-1 truncate";
const FOUND_BY = "shrink-0 text-small text-text-muted";
const FOUND_SHA = "shrink-0 font-mono text-small text-text-muted";
const SEARCHED = "min-w-0 flex-1 truncate";

/** Names a run of lines as a reader counts them, one line on its own. */
function linesNamed(lines: LineSpan, word: "line" | "Line"): string {
	if (lines.first === lines.last) return `${word} ${lines.first}`;

	return `${word}s ${lines.first}–${lines.last}`;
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

/** What a row hides past its two lines: the whole subject, the exact time, and
 *  the path the file had in that change, which the row names only where a rename
 *  or a copy changed it, so the rows under a rename do not each repeat it. */
function hoverOf(change: FileChange): string {
	return `${change.summary}\n${change.authorName} · ${exactLabel(change.authorTime)}\n${displayPath(change.path)}`;
}

/** Offers a row's commit to the graph and its SHA to the clipboard, from any
 *  row, so the reader need not choose a version to reach its commit. */
async function showMenu(event: MouseEvent, change: FileChange) {
	event.preventDefault();
	const { Menu, MenuItem } = await nativeMenu();
	const items = await Promise.all([
		MenuItem.new({
			text: "Show in graph",
			action: () => onshowcommit(change.commit),
		}),
		MenuItem.new({
			text: "Copy SHA",
			action: () => void copySha(change.commit),
		}),
	]);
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
		if (chosen == null) return;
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
	A file's history, newest first, through its renames. A press on a change
	shows the file as that change left it; the arrows step to the next version
	either way, and Back and Forward retrace the versions read. Each change's
	SHA copies itself beside its row, so copying it leaves the version alone.
-->
<section
	aria-label={title}
	class={PANEL}
	use:filterShortcut={() => (finding = true)}
>
	<div class={LAYOUT}>
		<div class={BAR}>
			<span class={TITLE}
				><History size={14} aria-hidden="true" />
				<span class="truncate">{title}</span></span
			>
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
			<Button
				icon
				size="sm"
				variant="ghost"
				aria-label="Find a version"
				aria-haspopup="dialog"
				aria-keyshortcuts="/"
				tooltip="Find a version (/)"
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
		</div>
		<div class={BAND}>
			{#if visit.followedFrom}
				{@const from = displayPath(visit.followedFrom.path)}
				{@const sha = visit.followedFrom.commit.slice(0, 7)}
				<div class={BAND_LINE}>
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
			<div class={BAND_LINE}>
				<span class={NAME}
					><Button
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
					></span
				>
				{#if chosen != null}
					<span class={COUNT}
						><span aria-hidden="true">{visit.chosen + 1} / {total}</span
						><span class="sr-only"
							>Version {visit.chosen + 1} of {total}</span
						></span
					>
				{:else if visit.changes.length > 0}
					<span class={COUNT}
						>{total} {total === "1" ? "version" : "versions"}</span
					>
				{/if}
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
			</div>
			<div class={BAND_LINE}>
				<span class={DIRECTORY} title={path}>{named.directory}</span>
				{#if span !== undefined}
					<span class={SPAN}>{linesNamed(span, "Line")}</span>
				{/if}
				{#if start !== ""}
					<span class="shrink-0 text-small text-text-muted">From</span>
					<Badge
						title="Copy SHA"
						aria-label="Copy SHA {start.slice(0, 7)}, where the history starts"
						onclick={() => void copySha(start)}
						>{start.slice(0, 7)}</Badge
					>
				{/if}
			</div>
		</div>
		<div class={SCROLL}>
			<div
				bind:this={list}
				role="listbox"
				tabindex="0"
				aria-label="Versions of {versionsOf}"
				class={LIST}
				onkeydown={keyed}
			>
				{#each visit.changes as change, at (change.commit)}
					{@const event = changeEvent(change.change)}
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
						ondblclick={() => onshowcommit(change.commit)}
						oncontextmenu={(e: MouseEvent) => void showMenu(e, change)}
						><span class={ENTRY}
							><Avatar
								name={change.authorName}
								size={20}
								checked={at === visit.chosen}
							/><span class={LINES}
								><span data-testid="file-change-summary" class={SUBJECT}
									>{change.summary}</span
								>
								{#if event !== null}
									<span data-testid="file-change-event" class={EVENT}
										>{event}</span
									>
								{/if}
								{#if change.lines !== null}
									{@const wrote = change.lines.find((line) => line.written)}
									{#if wrote !== undefined}
										<span class={EXCERPT}>{wrote.text}</span>
									{:else if change.lines.length > 0}
										<span class={REMOVED}>Removed lines</span>
									{/if}
								{/if}
								<span class={META}
									>{change.authorName} ·
									<time
										datetime={new Date(change.authorTime * 1000).toISOString()}
										>{relativeLabel(change.authorTime, currentMinute())}</time
									></span
								></span
							></span
						>
						{#snippet actions()}
							<Badge
								tabindex={-1}
								title="Copy SHA"
								aria-label="Copy SHA {short}"
								onclick={() => void copySha(change.commit)}
								>{short}</Badge
							>
						{/snippet}
					</Row>
				{/each}
			</div>
			{#if visit.more}
				<span class="flex justify-center">
					<Button
						size="sm"
						busy={loading}
						onclick={() => void visit.loadOlder()}
						>Show older changes</Button
					>
				</span>
			{:else if whole}
				<span class={END}>Beginning of {title.toLowerCase()}</span>
			{/if}
			<StatusLine
				tone={failure !== null ? "fault" : loading ? "busy" : undefined}
				children={failure !== null ? failed : loading ? reading : empty}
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

{#snippet failed()}
	{failure}
{/snippet}

{#snippet reading()}
	{span === undefined
		? "Reading the file's history…"
		: "Reading the lines' history…"}
{/snippet}

{#snippet nothing()}
	{span === undefined
		? "No commit changed this file."
		: "No commit changed these lines."}
{/snippet}

{#snippet retry()}
	<Button size="sm" onclick={() => void visit.retry()}>Retry</Button>
{/snippet}

<style>
.history {
	container: file-history / inline-size;
}

/* Without this the Button's shrink-0 pushes the count and the arrows out of
   the band on a long name. */
.history-name > :global(button) {
	min-width: 0;
	flex-shrink: 1;
}

@container file-history (min-width: 640px) {
	.history-layout {
		display: grid;
		grid-template-columns: minmax(0, 1fr) auto;
		grid-template-rows: auto minmax(0, 1fr);
	}
	.history-bar {
		grid-area: 1 / 2;
	}
	.history-band {
		grid-area: 1 / 1;
		flex-direction: row;
		align-items: center;
		gap: var(--space-3);
	}
	.history-name {
		flex: 0 1 auto;
	}
	.history-directory,
	.history-return-sha {
		display: none;
	}
	.history-scroll {
		grid-area: 2 / 1 / 3 / -1;
	}
	.history-entry {
		align-items: center;
	}
	.history-lines {
		display: grid;
		flex: 1;
		grid-template-columns: minmax(0, 1fr) minmax(0, auto) 22ch;
		align-items: center;
		column-gap: var(--space-3);
	}
	.history-subject {
		grid-column: 1;
		display: block;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.history-event {
		grid-column: 2;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.history-meta {
		grid-column: 3;
		text-align: end;
	}
	.history-excerpt {
		grid-column: 1 / -1;
	}
}
</style>
