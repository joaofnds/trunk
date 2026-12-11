<script lang="ts">
import ArrowDown from "@lucide/svelte/icons/arrow-down";
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import Search from "@lucide/svelte/icons/search";
import Sortable from "sortablejs";
import { copySha } from "../lib/clipboard.js";
import { MESSAGE_FLOOR } from "../lib/column-widths.js";
import { exactDate } from "../lib/exact-date.js";
import { findScope } from "../lib/find-scope.js";
import { COLUMN_PADDING_X } from "../lib/graph-constants.js";
import { safeInvoke } from "../lib/invoke.js";
import { onMac } from "../lib/keyboard.js";
import type { MatchRange } from "../lib/literal-pattern.js";
import { nativeMenu } from "../lib/native-menu.js";
import { currentMinute } from "../lib/now.svelte.js";
import { validateRebasePlan } from "../lib/rebase-validation.js";
import { relativeLabel } from "../lib/relative-time.js";
import type {
	RebaseColumnVisibility,
	RebaseColumnWidths,
} from "../lib/store.js";
import {
	getRebaseColumnVisibility,
	getRebaseColumnWidths,
	setRebaseColumnVisibility,
	setRebaseColumnWidths,
} from "../lib/store.js";
import { measureTextWidth } from "../lib/text-measure.js";
import { showToast } from "../lib/toast.svelte.js";
import type { RebaseBase, RebaseTodoItem } from "../lib/types.js";
import Button from "../lib/ui/Button.svelte";
import Chip from "../lib/ui/Chip.svelte";
import Dialog from "../lib/ui/Dialog.svelte";
import Keycap from "../lib/ui/Keycap.svelte";
import LinkButton from "../lib/ui/LinkButton.svelte";
import Splitter from "../lib/ui/Splitter.svelte";
import TextArea from "../lib/ui/TextArea.svelte";
import TextField from "../lib/ui/TextField.svelte";
import { registerUpdateBlocker } from "../lib/updates-context.js";
import BranchChip from "./BranchChip.svelte";
import CommitChip from "./CommitChip.svelte";
import PaneFind from "./PaneFind.svelte";

type RebaseAction = "pick" | "squash" | "reword" | "drop";

interface RebaseCommit {
	oid: string;
	shortOid: string;
	summary: string;
	authorName: string;
	authorTimestamp: number;
	action: RebaseAction;
	newMessage: string | null;
}

interface Props {
	repoPath: string;
	commits: RebaseTodoItem[];
	branchName: string;
	base: RebaseBase;
	onclose: () => void;
	onstart: (
		items: {
			oid: string;
			action: string;
			summary: string;
			newMessage: string | null;
		}[],
	) => Promise<void>;
	onfocuschange?: (oid: string) => void;
}

let {
	repoPath,
	commits,
	branchName,
	base,
	onclose,
	onstart,
	onfocuschange,
}: Props = $props();

function toRebaseCommits(source: RebaseTodoItem[]): RebaseCommit[] {
	// Reverse: backend sends oldest-first (for git), but we display newest-first (like the graph)
	return source.toReversed().map((c) => ({
		oid: c.oid,
		shortOid: c.short_oid,
		summary: c.summary,
		authorName: c.author_name,
		authorTimestamp: c.author_timestamp,
		action: "pick" as RebaseAction,
		newMessage: null,
	}));
}

let items = $state<RebaseCommit[]>([]);
let originalItems = $state<RebaseCommit[]>([]);

// Initialize and reinitialize when the commits prop changes
$effect(() => {
	items = toRebaseCommits(commits);
	originalItems = structuredClone(toRebaseCommits(commits));
});

let focusedIndex = $state<number>(0);
let editorEl: HTMLDivElement | undefined = $state();
let headerEl: HTMLDivElement | undefined = $state();
const uid = $props.id();
const messageEditorId = `${uid}-message-editor`;
let listEl: HTMLDivElement | undefined = $state();

interface PlanMatch extends MatchRange {
	row: number;
	field: "message" | "sha";
}

let planFind = $state<ReturnType<typeof PaneFind<PlanMatch>>>();
const found = $derived(planFind?.currentMatch());

export function openFind() {
	if (!starting) planFind?.openFind();
}

function messageMatch(text: string, needle: string): MatchRange | undefined {
	const lower = text.toLowerCase();
	const at = lower.indexOf(needle);
	if (at < 0) return;
	const until = at + needle.length;
	if (lower.length === text.length) return { start: at, end: until };

	// Lowercasing İ produces two code points. Any hit touching either
	// belongs to the same source letter when the row paints the result.
	let lowerOffset = 0;
	let start = 0;
	let end = 0;
	for (const letter of text) {
		if (lowerOffset <= at) start = end;
		end += letter.length;
		lowerOffset += letter.toLowerCase().length;
		if (lowerOffset >= until) break;
	}
	return { start, end };
}

function matchingCommits(query: string): PlanMatch[] {
	const needle = query.toLowerCase();
	const rows: PlanMatch[] = [];
	for (const [row, item] of items.entries()) {
		const hit = messageMatch(item.newMessage ?? item.summary, needle);
		if (hit) {
			rows.push({ row, field: "message", ...hit });
		} else if (item.oid.startsWith(needle)) {
			rows.push({ row, field: "sha", start: 0, end: query.length });
		}
	}
	return rows;
}

// Finding only moves the reading position. Selecting a row reads its files
// and stats, so commit that selection once when the reader leaves Find.
$effect(() => {
	if (found)
		listEl
			?.querySelector("mark")
			?.scrollIntoView({ block: "nearest", inline: "nearest" });
});

function leaveFind(match: PlanMatch | undefined) {
	if (editingIdx !== null) {
		document.getElementById(messageEditorId)?.querySelector("input")?.focus();
		return;
	}
	if (match) focusedIndex = match.row;
	listEl
		?.querySelector<HTMLElement>(`[data-rebase-row="${focusedIndex}"]`)
		?.focus();
}

// Inline message editor state
let editingIdx = $state<number | null>(null);
let editingSummary = $state("");
let editingBody = $state("");
// What the editor opened with, and whether opening it turned a pick into a
// reword, so an edit that changed nothing changes nothing in the plan either.
let editingSeed = { summary: "", body: "" };
let editingTurnedPick = false;
let columnWidths = $state<RebaseColumnWidths>({
	sha: 80,
	author: 120,
	date: 100,
});
let columnVisibility = $state<RebaseColumnVisibility>({
	sha: true,
	author: true,
	date: true,
});
// A width or a shown column the user changes before the saved one is read
// keeps the change, so the late read does not undo it.
let columnWidthsChanged = false;
let columnVisibilityChanged = false;

// Validate in git order (oldest-first = reversed display), remap indices back to display order
let validationErrors = $derived.by(() => {
	const gitOrder = items.toReversed();
	const errors = validateRebasePlan(gitOrder);
	const lastIdx = items.length - 1;
	return errors.map((e) => ({ ...e, index: lastIdx - e.index }));
});
let hasChanges = $derived(
	JSON.stringify(items) !== JSON.stringify(originalItems),
);
let canStart = $derived(validationErrors.length === 0);
let starting = $state(false);
const nowMinute = $derived(currentMinute());

// Emit focus change when focused commit changes
$effect(() => {
	if (items[focusedIndex]) onfocuschange?.(items[focusedIndex].oid);
});

// Load persisted column state on mount
$effect(() => {
	getRebaseColumnWidths()
		.then((w) => {
			if (!columnWidthsChanged) columnWidths = w;
		})
		.catch(reportColumnsUnread);
	getRebaseColumnVisibility()
		.then((v) => {
			if (!columnVisibilityChanged) columnVisibility = v;
		})
		.catch(reportColumnsUnread);
});

// --- Helpers ---

function actionColor(action: string): string {
	switch (action) {
		case "pick":
			return "var(--color-success)";
		case "reword":
			return "var(--color-warning)";
		case "squash":
			return "var(--color-accent-alt)";
		case "drop":
			return "var(--color-danger)";
		default:
			return "var(--color-text-muted)";
	}
}

function errorForIndex(idx: number): string | null {
	const err = validationErrors.find((e) => e.index === idx);
	return err ? err.message : null;
}

// --- Column resize ---

const HEADER_FONT = "11px ui-sans-serif, system-ui, sans-serif";
const HEADER_PAD = 2 * COLUMN_PADDING_X;
const headerMinSha = measureTextWidth("SHA", HEADER_FONT) + HEADER_PAD;
const headerMinAuthor = measureTextWidth("Author", HEADER_FONT) + HEADER_PAD;
const headerMinDate = measureTextWidth("Date", HEADER_FONT) + HEADER_PAD;

const MIN_WIDTHS: RebaseColumnWidths = {
	sha: headerMinSha,
	author: headerMinAuthor,
	date: headerMinDate,
};
const metadataColumns = ["sha", "author", "date"] as const;
const tableTracks = $derived.by(() => {
	const visible = metadataColumns.filter((column) => columnVisibility[column]);
	const metadataFloor = visible.reduce(
		(sum, column) => sum + MIN_WIDTHS[column],
		0,
	);
	const room = `100% - var(--rebase-action-width) - ${metadataFloor}px`;
	const message = `minmax(clamp(0px, ${room}, ${MESSAGE_FLOOR}px), 1fr)`;
	return [
		"var(--rebase-action-width)",
		message,
		...visible.map(
			(column) => `minmax(${MIN_WIDTHS[column]}px, ${columnWidths[column]}px)`,
		),
	].join(" ");
});

const MAX_WIDTHS: RebaseColumnWidths = { sha: 120, author: 400, date: 400 };

function resizeColumn(column: keyof RebaseColumnWidths, width: number) {
	const clamped = Math.max(
		MIN_WIDTHS[column],
		Math.min(MAX_WIDTHS[column], width),
	);
	columnWidths = { ...columnWidths, [column]: clamped };
	columnWidthsChanged = true;
}

function reportColumnsUnsaved() {
	showToast("Could not save the rebase editor's columns", "error");
}

function reportColumnsUnread() {
	showToast("Could not load the rebase editor's columns", "error");
}

function startColumnResize(column: keyof RebaseColumnWidths, e: MouseEvent) {
	e.preventDefault();
	const startX = e.clientX;
	const startWidth = columnWidths[column];

	function onMouseMove(ev: MouseEvent) {
		resizeColumn(column, startWidth - (ev.clientX - startX));
	}

	function onMouseUp() {
		void setRebaseColumnWidths(columnWidths).catch(reportColumnsUnsaved);
		window.removeEventListener("mousemove", onMouseMove);
		window.removeEventListener("mouseup", onMouseUp);
	}

	window.addEventListener("mousemove", onMouseMove);
	window.addEventListener("mouseup", onMouseUp);
}

function stepColumn(column: keyof RebaseColumnWidths, delta: number) {
	const before = columnWidths[column];
	resizeColumn(column, before - delta);

	if (columnWidths[column] !== before)
		void setRebaseColumnWidths(columnWidths).catch(reportColumnsUnsaved);
}

// --- Header context menu ---

function openMenuIfOnHeader(e: MouseEvent) {
	if (!(e.target instanceof Node) || !headerEl?.contains(e.target)) return;

	void showHeaderContextMenu(e);
}

async function showHeaderContextMenu(e: MouseEvent) {
	e.preventDefault();
	const cols: { key: keyof RebaseColumnVisibility; label: string }[] = [
		{ key: "sha", label: "SHA" },
		{ key: "author", label: "Author" },
		{ key: "date", label: "Date" },
	];
	const { CheckMenuItem, Menu } = await nativeMenu();
	const menuItems = await Promise.all(
		cols.map((col) =>
			CheckMenuItem.new({
				text: col.label,
				checked: columnVisibility[col.key],
				action: () => {
					columnVisibilityChanged = true;
					columnVisibility = {
						...columnVisibility,
						[col.key]: !columnVisibility[col.key],
					};
					void setRebaseColumnVisibility(columnVisibility).catch(
						reportColumnsUnsaved,
					);
				},
			}),
		),
	);
	const menu = await Menu.new({ items: menuItems });
	await menu.popup();
}

// --- A row's action ---

const ACTIONS: { action: RebaseAction; label: string }[] = [
	{ action: "pick", label: "Pick" },
	{ action: "reword", label: "Reword" },
	{ action: "squash", label: "Squash" },
	{ action: "drop", label: "Drop" },
];

function actionLabel(action: RebaseAction): string {
	return ACTIONS.find((choice) => choice.action === action)?.label ?? action;
}

function chooseAction(idx: number, action: RebaseAction) {
	items[idx].action = action;

	if (action === "reword" || action === "squash") openMessageEditor(idx);
}

async function showActionMenu(idx: number) {
	const { CheckMenuItem, Menu } = await nativeMenu();
	const menuItems = await Promise.all(
		ACTIONS.map(({ action, label }) =>
			CheckMenuItem.new({
				text: label,
				checked: items[idx].action === action,
				action: () => chooseAction(idx, action),
			}),
		),
	);
	const menu = await Menu.new({ items: menuItems });
	await menu.popup();
}

// --- Drag-and-drop (SortableJS) ---

$effect(() => {
	if (!listEl) return;
	const sortable = Sortable.create(listEl, {
		animation: 150,
		forceFallback: true,
		ghostClass: "rebase-row-ghost",
		chosenClass: "rebase-row-chosen",
		dragClass: "rebase-row-drag",
		fallbackClass: "rebase-row-fallback",
		filter: "[data-rebase-action]",
		preventOnFilter: false,
		disabled: starting,
		onStart: (e) => {
			if (e.oldIndex != null) focusedIndex = e.oldIndex;
		},
		onEnd: (e) => {
			if (e.oldIndex == null || e.newIndex == null || e.oldIndex === e.newIndex)
				return;
			// Update state — {#key items} forces full DOM recreation so no conflict
			const updated = [...items];
			const [moved] = updated.splice(e.oldIndex, 1);
			updated.splice(e.newIndex, 0, moved);
			items = updated;
			focusedIndex = e.newIndex;
		},
	});
	return () => sortable.destroy();
});

// --- Keyboard shortcuts ---

function scrollRowIntoView(idx: number) {
	const row = listEl?.querySelector(`[data-rebase-row="${idx}"]`);
	row?.scrollIntoView({ block: "nearest" });
}

function handleEditorKeydown(e: KeyboardEvent) {
	if (!(e.target instanceof Element) || !editorEl?.contains(e.target)) return;
	if (starting || e.defaultPrevented) return;

	if (e.target.closest(`#${CSS.escape(messageEditorId)}`)) {
		e.stopPropagation();
		if (e.key === "Escape") handleMessageCancel();
		return;
	}

	if (e.target.closest("input, textarea, search")) return;

	switch (e.key) {
		case "p":
		case "P":
			e.preventDefault();
			items[focusedIndex].action = "pick";
			if (focusedIndex < items.length - 1) {
				focusedIndex += 1;
				scrollRowIntoView(focusedIndex);
			}
			break;
		case "s":
		case "S":
			e.preventDefault();
			items[focusedIndex].action = "squash";
			if (focusedIndex < items.length - 1) {
				focusedIndex += 1;
				scrollRowIntoView(focusedIndex);
			}
			break;
		case "r":
		case "R":
			e.preventDefault();
			items[focusedIndex].action = "reword";
			openMessageEditor(focusedIndex);
			break;
		case "d":
		case "D":
			e.preventDefault();
			items[focusedIndex].action = "drop";
			if (focusedIndex < items.length - 1) {
				focusedIndex += 1;
				scrollRowIntoView(focusedIndex);
			}
			break;
		case "ArrowUp":
			e.preventDefault();
			if (e.shiftKey && focusedIndex > 0) {
				const updated = [...items];
				[updated[focusedIndex - 1], updated[focusedIndex]] = [
					updated[focusedIndex],
					updated[focusedIndex - 1],
				];
				items = updated;
				focusedIndex -= 1;
			} else if (!e.shiftKey) {
				focusedIndex = Math.max(0, focusedIndex - 1);
			}
			scrollRowIntoView(focusedIndex);
			break;
		case "ArrowDown":
			e.preventDefault();
			if (e.shiftKey && focusedIndex < items.length - 1) {
				const updated = [...items];
				[updated[focusedIndex], updated[focusedIndex + 1]] = [
					updated[focusedIndex + 1],
					updated[focusedIndex],
				];
				items = updated;
				focusedIndex += 1;
			} else if (!e.shiftKey) {
				focusedIndex = Math.min(items.length - 1, focusedIndex + 1);
			}
			scrollRowIntoView(focusedIndex);
			break;
		case "Escape":
			if (editingIdx !== null) {
				e.preventDefault();
				handleMessageCancel();
			}
			break;
	}
}

function autofocus(node: HTMLElement) {
	node.focus();
}

function selectAll(node: HTMLInputElement) {
	requestAnimationFrame(() => {
		node.focus();
		node.select();
	});
}

// --- Inline message editor ---

function splitMessage(message: string): { summary: string; body: string } {
	const lines = message.split("\n");
	return {
		summary: lines[0] ?? "",
		body: lines.slice(1).join("\n").replace(/^\n/, ""),
	};
}

function joinMessage(summary: string, body: string): string {
	return body.trim() ? `${summary.trim()}\n\n${body.trim()}` : summary.trim();
}

async function fullMessage(oid: string): Promise<string> {
	const detail = await safeInvoke<{ summary: string; body: string | null }>(
		"get_commit_detail",
		{ path: repoPath, oid },
	);
	return joinMessage(detail.summary, detail.body ?? "");
}

/** The message the editor opens with: the one written here before, or the
 *  commit's own, with a squash's predecessor's message above it as git would
 *  combine them. */
async function messageToEdit(idx: number): Promise<{
	summary: string;
	body: string;
}> {
	const item = items[idx];
	if (item.newMessage != null) return splitMessage(item.newMessage);

	if (item.action === "squash") {
		const pred = items[idx + 1];
		try {
			const [predMessage, squashMessage] = await Promise.all([
				fullMessage(pred.oid),
				fullMessage(item.oid),
			]);
			return splitMessage(`${predMessage}\n\n${squashMessage}`);
		} catch {
			return { summary: `${pred.summary}\n\n${item.summary}`, body: "" };
		}
	}

	try {
		return splitMessage(await fullMessage(item.oid));
	} catch {
		return { summary: item.summary, body: "" };
	}
}

async function openMessageEditor(idx: number) {
	const item = items[idx];
	if (starting || item.action === "drop") return;
	// A squash's predecessor sits below it in display order, and validation
	// keeps a squash off the oldest row.
	if (item.action === "squash" && idx + 1 >= items.length) return;
	focusedIndex = idx;

	const seed = await messageToEdit(idx);
	editingSummary = seed.summary;
	editingBody = seed.body;
	editingSeed = seed;
	editingTurnedPick = item.action === "pick";
	if (editingTurnedPick) item.action = "reword";
	editingIdx = idx;
}

function handleMessageUpdate() {
	if (editingIdx === null) return;
	const item = items[editingIdx];
	const message = joinMessage(editingSummary, editingBody);
	if (message === joinMessage(editingSeed.summary, editingSeed.body)) {
		handleMessageCancel();
		return;
	}

	item.newMessage = message;
	item.summary = editingSummary.trim();
	editingIdx = null;
}

function handleMessageCancel() {
	if (editingIdx !== null && editingTurnedPick)
		items[editingIdx].action = "pick";
	editingIdx = null;
}

// --- Toolbar handlers ---

function handleReset() {
	items = toRebaseCommits(commits);
	focusedIndex = 0;
}

function handleCancel() {
	onclose();
}

async function handleStartRebase() {
	if (!canStart || starting) return;

	// Reverse back to oldest-first for git's rebase todo
	const reversed = items.toReversed();
	starting = true;
	try {
		await onstart(
			reversed.map((i) => ({
				oid: i.oid,
				action: i.action,
				summary: i.summary,
				newMessage: i.newMessage,
			})),
		);
	} finally {
		starting = false;
	}
}
registerUpdateBlocker(
	() => "Finish or cancel the rebase editor before restarting.",
);
</script>

{#snippet passage(text: string, match: MatchRange)}
	{text.slice(0, match.start)}<mark
		class="find-match inline-block max-w-full align-middle whitespace-pre-wrap wrap-anywhere"
		>{text.slice(match.start, match.end)}</mark
	>{text.slice(match.end)}
{/snippet}

<svelte:document
	onkeydown={handleEditorKeydown}
	oncontextmenu={openMenuIfOnHeader}
/>

{#snippet leadingEdge(column: keyof RebaseColumnWidths, label: string)}
	<Splitter
		variant="column-leading"
		aria-label="Resize {label} column"
		value={columnWidths[column]}
		min={MIN_WIDTHS[column]}
		max={MAX_WIDTHS[column]}
		onstep={(delta) => stepColumn(column, delta)}
		onmousedown={(e) => startColumnResize(column, e)}
	/>
{/snippet}

<div
	class="rebase-editor keyed-list"
	style:--rebase-columns={tableTracks}
	tabindex="-1"
	aria-owns={editingIdx === null ? undefined : messageEditorId}
	bind:this={editorEl}
	{@attach findScope(openFind, () => planFind?.closeFind() ?? false)}
	use:autofocus
>
	<!-- Header -->
	<div class="rebase-toolbar">
		<div class="rebase-toolbar-left">
			<span class="rebase-toolbar-title">Interactive Rebase</span>
			<span class="rebase-toolbar-meta"
				>Rebasing
				<BranchChip name={branchName} />
				onto
				{#if base.kind === "branch"}
					<BranchChip name={base.name} />
				{:else if base.kind === "commit"}
					<CommitChip oid={base.oid} />
				{:else}
					<Chip variant="label">root</Chip>
				{/if}</span
			>
		</div>
		<div class="rebase-toolbar-right">
			<Button
				icon
				size="sm"
				variant="ghost"
				aria-label="Find in rebase plan"
				tooltip={`Find in rebase plan (${onMac() ? "⌘" : "Ctrl+"}F)`}
				disabled={starting}
				onclick={openFind}
				><Search size={14} /></Button
			>
			<Button size="sm" disabled={!hasChanges || starting} onclick={handleReset}
				>Reset</Button
			>
		</div>
	</div>

	<PaneFind
		bind:this={planFind}
		placeholder="Find in rebase plan…"
		matches={matchingCommits}
		onclose={leaveFind}
	/>

	<!-- Column header -->
	<div class="rebase-header" bind:this={headerEl}>
		<div style:padding="0 {COLUMN_PADDING_X}px"> Action </div>
		<div style:padding="0 {COLUMN_PADDING_X}px">Message</div>
		{#if columnVisibility.sha}
			<div
				class="relative flex h-full items-center"
				style:padding="0 {COLUMN_PADDING_X}px"
			>
				SHA
				{@render leadingEdge("sha", "SHA")}
			</div>
		{/if}
		{#if columnVisibility.author}
			<div
				class="relative flex h-full items-center"
				style:padding="0 {COLUMN_PADDING_X}px"
			>
				Author
				{@render leadingEdge("author", "Author")}
			</div>
		{/if}
		{#if columnVisibility.date}
			<div
				class="relative flex h-full items-center"
				style:padding="0 {COLUMN_PADDING_X}px"
			>
				Date
				{@render leadingEdge("date", "Date")}
			</div>
		{/if}
	</div>

	<!-- Commit list: {#key} forces DOM recreation after reorder so SortableJS and Svelte don't fight -->
	{#key items}
		<div
			class="rebase-list"
			role="listbox"
			aria-label="Commits to rebase"
			bind:this={listEl}
		>
			{#each items as item, idx (item.oid)}
				{@const match = found?.row === idx ? found : undefined}
				{@const message = item.newMessage ?? item.summary}
				<div class="rebase-row-wrapper">
					<div
						class="rebase-row"
						class:h-row={!match}
						role="option"
						aria-selected={focusedIndex === idx}
						aria-describedby={errorForIndex(idx)
							? `${uid}-error-${idx}`
							: undefined}
						tabindex="0"
						class:rebase-row-focused={focusedIndex === idx}
						class:rebase-row-match={!!match}
						class:rebase-row-drop={item.action === "drop"}
						class:rebase-row-squash={item.action === "squash"}
						data-rebase-row={idx}
						onclick={() => (focusedIndex = idx)}
						onkeydown={(e) => {
							if (e.target !== e.currentTarget) return;
							if (e.key === "Enter") {
								e.preventDefault();
								if (item.action !== "drop") openMessageEditor(idx);
							} else if (e.key === " ") {
								e.preventDefault();
								focusedIndex = idx;
							}
						}}
						ondblclick={() => {
							if (item.action !== "drop") openMessageEditor(idx);
						}}
					>
						{#if item.action === "squash"}
							<span class="rebase-squash-arrow"><ArrowDown size={12} /></span>
						{/if}
						<!-- Action column -->
						<div
							class="rebase-cell-action min-h-row"
							style:padding="0 {COLUMN_PADDING_X}px"
						>
							<span
								class="rebase-action-dot"
								style:background={actionColor(item.action)}
							></span>
							<Button
								variant="ghost"
								size="sm"
								aria-label="Action for {item.summary}"
								aria-haspopup="menu"
								data-rebase-action
								disabled={starting}
								onclick={(e) => {
									e.stopPropagation();
									void showActionMenu(idx);
								}}
								>{actionLabel(item.action)}<ChevronDown size={12} /></Button
							>
						</div>

						<!-- Message column -->
						<div
							class="rebase-cell rebase-cell-message"
							style:padding="0 {COLUMN_PADDING_X}px"
						>
							{#if match?.field === "message"}
								<span
									class="block overflow-hidden"
									class:rebase-text-drop={item.action === "drop"}
									>{@render passage(message, match)}</span
								>
							{:else}
								<span class:rebase-text-drop={item.action === "drop"}
									>{message}</span
								>
							{/if}
						</div>

						<!-- SHA column -->
						{#if columnVisibility.sha}
							<div class="rebase-cell" style:padding="0 {COLUMN_PADDING_X}px">
								<LinkButton
									mono
									truncate
									title="Copy SHA"
									onclick={(e) => {
										e.stopPropagation();
										copySha(item.oid);
									}}
									onkeydown={(e) => e.stopPropagation()}
									ondblclick={(e) => e.stopPropagation()}
									>{item.shortOid}</LinkButton
								>
							</div>
						{/if}

						<!-- Author column -->
						{#if columnVisibility.author}
							<div class="rebase-cell" style:padding="0 {COLUMN_PADDING_X}px">
								<span class:rebase-text-drop={item.action === "drop"}
									>{item.authorName}</span
								>
							</div>
						{/if}

						<!-- Date column -->
						{#if columnVisibility.date}
							<div
								class="rebase-cell rebase-cell-date"
								style:padding="0 {COLUMN_PADDING_X}px"
							>
								<span
									class:rebase-text-drop={item.action === "drop"}
									use:exactDate={item.authorTimestamp}
									>{relativeLabel(item.authorTimestamp, nowMinute)}</span
								>
							</div>
						{/if}
						{#if match?.field === "sha"}
							<div
								class="col-span-full min-w-0 px-2 pb-1 break-all text-small font-mono text-text-muted"
							>
								SHA {@render passage(item.oid, match)}
							</div>
						{/if}
					</div>

					<!-- Validation error inline -->
					{#if errorForIndex(idx)}
						<div
							class="rebase-validation-error"
							id="{uid}-error-{idx}"
							aria-hidden="true"
						>
							{errorForIndex(idx)}
						</div>
					{/if}

					<!-- Floating message editor (absolute, doesn't push rows) -->
					{#if editingIdx === idx}
						<div class="rebase-msg-anchor">
							<Dialog
								variant="anchored"
								id={messageEditorId}
								tabindex={-1}
								title={items[editingIdx]?.action === "squash"
									? "Edit squash message"
									: "Reword commit message"}
							>
								<TextField
									tabindex={0}
									placeholder="Summary (required)"
									bind:value={editingSummary}
									{@attach selectAll}
								/>
								<TextArea
									placeholder="Body (optional)"
									tabindex={0}
									rows={4}
									bind:value={editingBody}
								/>
								<div class="rebase-msg-editor-buttons">
									<Button
										size="sm"
										variant="success"
										onclick={handleMessageUpdate}
										>Update Message</Button
									>
									<Button size="sm" onclick={handleMessageCancel}
										>Cancel</Button
									>
								</div>
							</Dialog>
						</div>
					{/if}
				</div>
			{/each}
		</div>
	{/key}

	<!-- Bottom bar -->
	<div class="rebase-bottombar">
		<ul class="rebase-shortcuts" aria-label="Keyboard shortcuts">
			{#each [
				["P", "Pick"],
				["S", "Squash"],
				["R", "Reword"],
				["D", "Drop"],
				["Shift+↑", "Move Up"],
				["Shift+↓", "Move Down"],
			] as [key, action] (key)}
				<li class="inline-flex items-center gap-1 whitespace-nowrap">
					<Keycap>{key}</Keycap>{action}
				</li>
			{/each}
		</ul>
		<div class="rebase-bottombar-right">
			<Button
				size="sm"
				aria-label="Cancel rebase preview"
				disabled={starting}
				onclick={handleCancel}
				>Cancel</Button
			>
			<Button
				size="sm"
				variant="success"
				disabled={!canStart}
				busy={starting}
				onclick={handleStartRebase}
				>Start Rebase</Button
			>
		</div>
	</div>
</div>

<style>
.rebase-editor {
	--rebase-action-width: calc(45 * var(--u) / 2);
	display: flex;
	flex-direction: column;
	height: 100%;
	background: var(--color-bg);
	outline: none;
}

/* --- Toolbar --- */

.rebase-toolbar {
	display: flex;
	align-items: center;
	justify-content: space-between;
	gap: var(--space-2);
	height: var(--bar-h);
	flex-shrink: 0;
	background: var(--color-surface);
	box-shadow: inset 0 -1px 0 var(--color-border);
	padding: 0 var(--space-3);
}

.rebase-toolbar-left {
	display: flex;
	align-items: center;
	gap: var(--space-2);
	min-width: 0;
}

.rebase-toolbar-title {
	flex-shrink: 0;
	white-space: nowrap;
	font-size: var(--text-body);
	font-weight: var(--weight-semibold);
	color: var(--color-text);
}

.rebase-toolbar-meta {
	display: flex;
	align-items: center;
	gap: var(--space-1);
	min-width: 0;
	white-space: nowrap;
	font-size: var(--text-callout);
	color: var(--color-text-muted);
}

.rebase-toolbar-right {
	display: flex;
	align-items: center;
	gap: var(--space-2);
}

.rebase-bottombar {
	display: flex;
	align-items: center;
	justify-content: space-between;
	flex-shrink: 0;
	padding: var(--space-2) var(--space-3);
	border-top: 1px solid var(--color-border);
	background: var(--color-surface);
}

.rebase-shortcuts {
	font-size: var(--text-small);
	color: var(--color-text-muted);
	display: flex;
	align-items: center;
	gap: var(--space-1) var(--space-2);
	flex-wrap: wrap;
}

.rebase-bottombar-right {
	display: flex;
	align-items: center;
	gap: var(--space-2);
}

/* --- Column header --- */

.rebase-header,
.rebase-row {
	display: grid;
	grid-template-columns: var(--rebase-columns);
}

.rebase-header {
	align-items: center;
	height: var(--bar-h);
	flex-shrink: 0;
	background: var(--color-surface);
	box-shadow: inset 0 -1px 0 var(--color-border);
	font-size: var(--text-small);
	color: var(--color-text-muted);
}

/* --- Commit list --- */

.rebase-list {
	flex: 1;
	overflow-y: auto;
}

.rebase-row {
	position: relative;
	align-items: center;
	font-size: var(--text-body);
	color: var(--color-text);
	cursor: grab;
}

.rebase-row:hover:not(.rebase-row-focused) {
	background: var(--color-surface);
}

.rebase-row-focused {
	background: var(--color-selected-row);
}

.rebase-row-match {
	outline: 2px solid var(--color-accent);
	outline-offset: -2px;
	background: var(--color-search-current);
}

.rebase-row-drop {
	opacity: var(--opacity-dimmed);
}

.rebase-row-squash {
	padding-left: var(--space-4);
}

.rebase-squash-arrow {
	position: absolute;
	left: calc(3 * var(--u) / 4);
	top: 50%;
	display: flex;
	transform: translateY(-50%);
	color: var(--color-accent-alt);
	z-index: 1;
	pointer-events: none;
}

:global(.rebase-row-ghost) {
	opacity: 0.4;
}

:global(.rebase-row-chosen) {
	background: var(--color-selected-row);
}

:global(.rebase-row-drag) {
	opacity: 0;
}

:global(.rebase-row-fallback) {
	background: var(--color-surface);
	box-shadow: var(--shadow-sm);
	opacity: 0.9;
}

.rebase-text-drop {
	text-decoration: line-through;
}

/* --- Cells --- */

.rebase-cell-action {
	display: flex;
	align-items: center;
	flex-shrink: 0;
	gap: var(--space-1);
}

.rebase-action-dot {
	display: inline-block;
	width: calc(3 * var(--u) / 2);
	height: calc(3 * var(--u) / 2);
	border-radius: 50%;
	vertical-align: middle;
	flex-shrink: 0;
}

.rebase-cell {
	overflow: hidden;
	text-overflow: ellipsis;
	white-space: nowrap;
}

.rebase-cell-date {
	color: var(--color-text-muted);
}

/* --- Inline message editor --- */

.rebase-row-wrapper {
	position: relative;
}

.rebase-msg-anchor {
	position: absolute;
	top: 100%;
	left: calc(12 * var(--u));
	right: calc(12 * var(--u));
	z-index: 10;
}

.rebase-msg-editor-buttons {
	display: flex;
	justify-content: flex-end;
	gap: var(--space-2);
}

/* --- Validation error --- */

.rebase-validation-error {
	background: var(--color-danger-bg-subtle);
	padding: var(--space-1) var(--space-3);
	font-size: var(--text-small);
	color: var(--color-danger);
}
</style>
