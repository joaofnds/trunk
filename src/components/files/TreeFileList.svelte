<script lang="ts">
import { tick } from "svelte";
import { ROW_HEIGHT } from "../../lib/chrome-heights.js";
import type { FileStatus } from "../../lib/command-replies.js";
import type { DirectoryNode } from "../../lib/files/build-tree.js";
import { FileListCursor } from "../../lib/files/file-list-cursor.svelte.js";
import { FileListRows } from "../../lib/files/file-list-rows.svelte.js";
import { FileListWindow } from "../../lib/files/file-list-window.svelte.js";
import type { FileKey } from "../../lib/files/file-status.js";
import type {
	DirectoryExpansion,
	FileTreeExpansion,
} from "../../lib/files/file-tree-expansion.svelte.js";
import type { FlatRow } from "../../lib/files/flatten-tree.js";
import type { FilteredFile } from "../../lib/files/path-filter.js";
import type { TallyMap } from "../../lib/review/comment-tallies.js";
import type { IndexAction } from "../../lib/staging/working-tree-file.js";
import DirectoryRow from "./DirectoryRow.svelte";
import FileRow from "./FileRow.svelte";

interface ListStaging {
	readonly action: IndexAction;
	readonly busy: ReadonlySet<string>;
	readonly onfile: (path: FileKey) => void;
	readonly onfolder: (path: FileKey) => void;
	readonly onfoldermenu: (event: MouseEvent, path: FileKey) => void;
}

interface Props {
	label: string;
	files: readonly FilteredFile[];
	treeMode: boolean;
	expansion: FileTreeExpansion;
	/** Null where the files are a commit's. */
	staging: ListStaging | null;
	onfileclick: (path: FileKey) => void;
	onfilecontextmenu: (
		event: MouseEvent,
		path: FileKey,
		status: FileStatus,
	) => void;
	selectedPath: FileKey | null;
	commentTallies: TallyMap;
}

const {
	label,
	files,
	treeMode,
	expansion,
	staging,
	onfileclick,
	onfilecontextmenu,
	selectedPath,
	commentTallies,
}: Props = $props();

const NO_FILES: ReadonlySet<string> = new Set();
const LIST = "keyed-list repo-rows flex-1 overflow-y-auto min-h-0 outline-none";

let list = $state<HTMLElement>();
let listFocused = $state(false);

const busy = $derived(staging?.busy ?? NO_FILES);
const rows = new FileListRows({
	files: () => files,
	treeMode: () => treeMode,
	expansion: () => expansion,
	busyFiles: () => busy,
});
const selectedRow = $derived(rows.indexShowing(selectedPath));
const inSight = new FileListWindow(() => rows.all.length);
const cursor = new FileListCursor({
	rows: () => rows.all,
	indexShowing: (path) => rows.indexShowing(path),
	treeMode: () => treeMode,
	selectedPath: () => selectedPath,
	reveal: (row) => inSight.reveal(row),
});
const shown = $derived(inSight.shown);
const shownRows = $derived(rows.all.slice(shown.start, shown.end));

/** What the list has, and what its rows would take with nothing to scroll. */
export function heights() {
	return {
		given: list?.getBoundingClientRect().height ?? 0,
		whole: rows.all.length * ROW_HEIGHT,
	};
}

export function directoryExpansion(): DirectoryExpansion {
	return rows.expansion;
}

export function setDirectoriesExpanded(shouldExpand: boolean) {
	preserveViewportForBulkChange(shouldExpand);
	expansion.setAll(shouldExpand);
}

export function preserveViewportForBulkChange(shouldExpand: boolean) {
	if (rows.changesWith(shouldExpand)) cursor.leaveSelectionInPlace();
}

// The cursor is drawn only while the list holds the focus, where the arrow
// keys move it. Otherwise the row that shows the open file is drawn as
// selected, and no row is while no file is open, so a list the user never
// touched shows no selection.
function isMarked(index: number): boolean {
	return index === (listFocused ? cursor.index : selectedRow);
}

function trackFocusLeaving(e: FocusEvent) {
	const next = e.relatedTarget;
	listFocused = next instanceof Node && list?.contains(next) === true;
}

async function trackTreeFocus(e: FocusEvent) {
	listFocused = true;
	const tree = list;
	if (e.target !== tree) return;

	const previous = e.relatedTarget;
	if (previous instanceof Node && tree?.contains(previous)) return;

	await tick();
	if (list === tree && document.activeElement === tree) {
		inSight.reveal(cursor.index);
	}
}

function takeFocus() {
	list?.focus({ preventScroll: true });
}

function toggle(directory: DirectoryNode) {
	cursor.followSelectionAgain();
	rows.toggle(directory);
}

function handleKeydown(e: KeyboardEvent) {
	const { index, row } = cursor;
	if (!row) return;

	// A directory's button holds the focus once clicked and answers Enter and
	// Space itself, so the list leaves those two to it.
	const fromRow = e.target !== e.currentTarget;
	if (fromRow && (e.key === "Enter" || e.key === " ")) return;

	cursor.place(index);
	press(e, row);
	if (cursor.index === index) return;

	if (fromRow) takeFocus();
	inSight.reveal(cursor.index);
	const moves = e.key === "ArrowDown" || e.key === "ArrowUp";
	if (moves && cursor.row?.type === "file") onfileclick(cursor.row.node.path);
}

function press(e: KeyboardEvent, row: FlatRow) {
	const directory = row.type === "directory" ? row : null;
	switch (e.key) {
		case "ArrowDown":
			cursor.move(1);
			break;
		case "ArrowUp":
			cursor.move(-1);
			break;
		case "ArrowRight":
			if (directory?.expanded) cursor.move(1);
			else if (directory) toggle(directory.node);
			break;
		case "ArrowLeft":
			if (directory?.expanded) toggle(directory.node);
			else cursor.moveToParent(row);
			break;
		case "Enter":
			if (directory) toggle(directory.node);
			else onfileclick(row.node.path);
			break;
		case " ":
			if (!directory) return;

			toggle(directory.node);
			break;
		default:
			return;
	}

	e.preventDefault();
}
</script>

{#snippet builtRows()}
	<div aria-hidden="true" style:height="{inSight.heightAbove}px"></div>
	{#each shownRows as row, shownIndex (`${row.type}:${row.node.path}`)}
		{@const i = shown.start + shownIndex}
		{#if row.type === "directory"}
			<DirectoryRow
				node={row.node}
				depth={row.depth}
				filtering={files[0]?.match !== undefined}
				expanded={row.expanded}
				selected={isMarked(i)}
				ontoggle={() => {
					cursor.place(i);
					toggle(row.node);
				}}
				staging={staging && {
					action: staging.action,
					run: () => staging.onfolder(row.node.path),
				}}
				oncontextmenu={staging &&
					((event) => staging.onfoldermenu(event, row.node.path))}
				{commentTallies}
				isLoading={rows.holdsBusyFile(row.node)}
			/>
		{:else}
			<FileRow
				file={row.node.file}
				role={treeMode ? "treeitem" : "option"}
				staging={staging && {
					action: staging.action,
					run: () => staging.onfile(row.node.path),
				}}
				isLoading={busy.has(row.node.path)}
				onclick={() => {
					cursor.place(i);
					onfileclick(row.node.path);
				}}
				onfocus={takeFocus}
				oncontextmenu={(event) =>
					onfilecontextmenu(event, row.node.path, row.node.file)}
				depth={treeMode ? row.depth : 0}
				selected={isMarked(i)}
				commentTally={commentTallies.get(row.node.path) ?? null}
			/>
		{/if}
	{/each}
	<div aria-hidden="true" style:height="{inSight.heightBelow}px"></div>
{/snippet}

<!--
	The list holds the focus and the keys for its files, so a file's button
	hands the focus back when a click gives it. The role is written out in each
	branch, since the compiler accepts a tabindex only on a role it can read.
-->
{#if treeMode}
	<div
		bind:this={list}
		{@attach inSight.hold}
		role="tree"
		aria-label={label}
		tabindex="0"
		onkeydown={handleKeydown}
		onfocusin={trackTreeFocus}
		onfocusout={trackFocusLeaving}
		class={LIST}
	>
		{@render builtRows()}
	</div>
{:else}
	<div
		bind:this={list}
		{@attach inSight.hold}
		role="listbox"
		aria-label={label}
		tabindex="0"
		onkeydown={handleKeydown}
		onfocusin={() => (listFocused = true)}
		onfocusout={trackFocusLeaving}
		class={LIST}
	>
		{@render builtRows()}
	</div>
{/if}
