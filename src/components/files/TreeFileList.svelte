<script lang="ts">
import { tick } from "svelte";
import type { FileStatus } from "../../lib/command-replies.js";
import type { DirectoryNode } from "../../lib/files/build-tree.js";
import { FileListCursor } from "../../lib/files/file-list-cursor.svelte.js";
import { FileListRows } from "../../lib/files/file-list-rows.svelte.js";
import { FileListWindow } from "../../lib/files/file-list-window.svelte.js";
import type { FileKey } from "../../lib/files/file-status.js";
import {
	type DirectoryExpansion,
	FileTreeExpansion,
} from "../../lib/files/file-tree-expansion.svelte.js";
import type { FlatRow } from "../../lib/files/flatten-tree.js";
import type { FilteredFile } from "../../lib/files/path-filter.js";
import type { TallyMap } from "../../lib/review/comment-tallies.js";
import DirectoryRow from "./DirectoryRow.svelte";
import FileRow from "./FileRow.svelte";

interface Props {
	files: FilteredFile[];
	treeMode: boolean;
	sharedExpansion?: FileTreeExpansion;
	filterQuery?: string;
	actionLabel: string;
	loadingFiles?: ReadonlySet<string>;
	onfileaction: (path: FileKey) => void;
	onfileclick?: (path: FileKey) => void;
	onfilecontextmenu?: (
		anchor: DOMRect | undefined,
		path: FileKey,
		status: FileStatus,
	) => void;
	ondirectoryaction?: (dirPath: FileKey) => void;
	ondirectorycontextmenu?: (
		anchor: DOMRect | undefined,
		dirPath: FileKey,
	) => void;
	selectedPath?: string | null;
	/** path → review-comment count for this list's OID. Empty (default) hides
	 *  all badges, which is how the toggle/active gate reaches the rows. */
	commentTallies?: TallyMap;
}

let {
	files,
	treeMode,
	sharedExpansion,
	filterQuery = "",
	actionLabel,
	loadingFiles,
	onfileaction,
	onfileclick,
	onfilecontextmenu,
	ondirectoryaction,
	ondirectorycontextmenu,
	selectedPath = null,
	commentTallies,
}: Props = $props();

const LIST = "keyed-list repo-rows flex-1 overflow-y-auto min-h-0 outline-none";

let list = $state<HTMLElement>();
let listFocused = $state(false);

const expansionState = $derived(
	sharedExpansion ??
		new FileTreeExpansion(
			() => treeMode,
			() => filterQuery,
		),
);
const rows = new FileListRows({
	files: () => files,
	treeMode: () => treeMode,
	expansion: () => expansionState,
	busyFiles: () => loadingFiles,
});
const inSight = new FileListWindow(() => rows.all.length);
const cursor = new FileListCursor({
	rows: () => rows.all,
	treeMode: () => treeMode,
	selectedPath: () => selectedPath,
	reveal: (row) => inSight.reveal(row),
});
const shown = $derived(inSight.shown);
const shownRows = $derived(rows.all.slice(shown.start, shown.end));

export function directoryExpansion(): DirectoryExpansion {
	return rows.expansion;
}

export function setDirectoriesExpanded(shouldExpand: boolean) {
	preserveViewportForBulkChange(shouldExpand);
	expansionState.setAll(shouldExpand);
}

export function preserveViewportForBulkChange(shouldExpand: boolean) {
	if (rows.changesWith(shouldExpand)) cursor.leaveSelectionInPlace();
}

// The cursor is drawn only while the list holds the focus, where the arrow
// keys move it. Otherwise the open file is drawn as selected, and no row is
// while no file is open, so a list the user never touched shows no selection.
function isMarked(index: number, row: FlatRow): boolean {
	if (listFocused) return index === cursor.index;

	return row.type === "file" && row.node.path === selectedPath;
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
	if (list === tree && document.activeElement === tree)
		inSight.reveal(cursor.index);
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

	if (e.key === "ContextMenu" || (e.key === "F10" && e.shiftKey)) {
		openMenu(e, row);
		return;
	}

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
	if (moves && cursor.row?.type === "file") onfileclick?.(cursor.row.node.path);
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
			else onfileclick?.(row.node.path);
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

function openMenu(e: KeyboardEvent, row: FlatRow) {
	const anchor = list
		?.querySelector('[aria-selected="true"]')
		?.getBoundingClientRect();
	if (row.type === "file" && onfilecontextmenu) {
		e.preventDefault();
		onfilecontextmenu(anchor, row.node.path, row.node.file);
	} else if (row.type === "directory" && ondirectorycontextmenu) {
		e.preventDefault();
		ondirectorycontextmenu(anchor, row.node.path);
	}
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
				selected={isMarked(i, row)}
				ontoggle={() => {
					cursor.place(i);
					toggle(row.node);
				}}
				actionLabel={ondirectoryaction ? actionLabel : ""}
				onaction={ondirectoryaction
					? () => ondirectoryaction(row.node.path)
					: undefined}
				oncontextmenu={ondirectorycontextmenu
					? () => ondirectorycontextmenu(undefined, row.node.path)
					: undefined}
				{commentTallies}
				isLoading={rows.holdsBusyFile(row.node)}
			/>
		{:else}
			<FileRow
				file={row.node.file}
				role={treeMode ? "treeitem" : "option"}
				{actionLabel}
				isLoading={loadingFiles?.has(row.node.path) ?? false}
				onaction={() => onfileaction(row.node.path)}
				onclick={() => {
					cursor.place(i);
					onfileclick?.(row.node.path);
				}}
				onfocus={takeFocus}
				oncontextmenu={onfilecontextmenu
					? () => onfilecontextmenu(undefined, row.node.path, row.node.file)
					: undefined}
				depth={treeMode ? row.depth : 0}
				selected={isMarked(i, row)}
				commentTally={commentTallies?.get(row.node.path) ?? null}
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
		tabindex="0"
		onkeydown={handleKeydown}
		onfocusin={() => (listFocused = true)}
		onfocusout={trackFocusLeaving}
		class={LIST}
	>
		{@render builtRows()}
	</div>
{/if}
