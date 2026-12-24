<script lang="ts" generics="T">
// A palette that finds one entry in a list as the user types: a field that
// narrows the list, arrow and page keys that move the selection, Enter or a
// click that reports the entry chosen, and Escape that reports a cancel. It
// mounts only the rows near the viewport, since a list can hold every file of
// a repository.

import { onMount, type Snippet } from "svelte";
import Dialog from "../lib/ui/Dialog.svelte";
import ListOption from "../lib/ui/ListOption.svelte";
import TextField from "../lib/ui/TextField.svelte";
import { distanceInto, rowsWithin } from "../lib/uniform-rows.js";

interface Props {
	/** The dialog's name for assistive tech. */
	title: string;
	/** The field's name for assistive tech. */
	label: string;
	placeholder: string;
	/** The list's name for assistive tech. */
	listLabel: string;
	/** The entries that match a query, best first. */
	find: (query: string) => readonly T[];
	/** What tells an entry from every other in the list. */
	keyOf: (entry: T) => string;
	/** What the palette says where no entry matches. */
	empty: string;
	/** A row's name for assistive tech. */
	rowLabel: (entry: T) => string;
	row: Snippet<[T]>;
	onchoose: (entry: T) => void;
	oncancel: () => void;
}

let {
	title,
	label,
	placeholder,
	listLabel,
	find,
	keyOf,
	empty,
	rowLabel,
	row,
	onchoose,
	oncancel,
}: Props = $props();

const listId = $props.id();
const statusId = `${listId}-status`;
let query = $state("");
let selectedIndex = $state(0);
let rowHeight = $state(0);
let viewportHeight = $state(0);
let scrollTop = $state(0);
let inputEl = $state<HTMLInputElement | null>(null);
let listEl: HTMLDivElement | undefined;
let rowProbe: HTMLDivElement | undefined;

onMount(() => {
	const list = listEl;
	const probe = rowProbe;
	if (!inputEl || !list || !probe) return;

	inputEl.focus({ preventScroll: true });

	const measure = () => {
		rowHeight = probe.getBoundingClientRect().height;
		viewportHeight = list.clientHeight;
		scrollTop = list.scrollTop;
		keepSelectionVisible();
	};
	measure();

	const observer = new ResizeObserver(measure);
	observer.observe(list);
	observer.observe(probe);

	return () => {
		observer.disconnect();
	};
});

const matches = $derived(find(query));
const viewportTop = $derived(
	Math.max(0, Math.min(scrollTop, matches.length * rowHeight - viewportHeight)),
);
const shown = $derived(
	rowHeight === 0
		? { start: 0, end: 0 }
		: rowsWithin(
				{
					top: viewportTop - viewportHeight,
					bottom: viewportTop + 2 * viewportHeight,
				},
				{ rowHeight, count: matches.length },
			),
);
const visible = $derived(matches.slice(shown.start, shown.end));
const activeOption = $derived(
	selectedIndex >= shown.start && selectedIndex < shown.end
		? optionId(selectedIndex)
		: undefined,
);

function optionId(index: number): string {
	return `${listId}-option-${index}`;
}

function handleInput(e: Event & { readonly currentTarget: HTMLInputElement }) {
	query = e.currentTarget.value;
	selectedIndex = 0;
	if (listEl) listEl.scrollTop = 0;
	scrollTop = 0;
}

function cancel(e: Event) {
	e.preventDefault();
	inputEl?.closest("dialog")?.close();
	oncancel();
}

function choose(entry: T) {
	inputEl?.closest("dialog")?.close();
	onchoose(entry);
}

function keepSelectionVisible() {
	if (rowHeight === 0 || viewportHeight === 0 || matches.length === 0) return;

	const top = viewportTop / rowHeight;
	const bottom = (viewportTop + viewportHeight) / rowHeight;
	const firstVisible = Math.floor(top);
	const lastVisible = Math.min(matches.length - 1, Math.ceil(bottom) - 1);
	const firstWhole = Math.ceil(top);
	const lastWhole = Math.min(lastVisible, Math.floor(bottom) - 1);
	const hasWholeRow = firstWhole <= lastWhole;

	if (selectedIndex < firstVisible) {
		selectedIndex = hasWholeRow ? firstWhole : firstVisible;
	} else if (selectedIndex > lastVisible) {
		selectedIndex = hasWholeRow ? lastWhole : lastVisible;
	}
}

function syncScroll(top: number) {
	if (scrollTop === top) return;

	scrollTop = top;
	keepSelectionVisible();
}

function handleKeydown(e: KeyboardEvent) {
	if (e.isComposing) return;

	if (e.key === "Escape") {
		e.stopPropagation();
		cancel(e);
		return;
	}

	if (listEl) syncScroll(listEl.scrollTop);

	if (e.key === "Enter") {
		e.preventDefault();
		const chosen = matches[selectedIndex];
		if (chosen) choose(chosen);
		return;
	}

	if (rowHeight === 0 || matches.length === 0) return;

	const step = stepOf(e.key);
	if (step === 0) return;

	e.preventDefault();
	selectedIndex = Math.max(
		0,
		Math.min(selectedIndex + step, matches.length - 1),
	);
	revealSelection();
}

/** How many entries `key` moves the selection by, 0 where it moves none. */
function stepOf(key: string): number {
	const page = Math.max(1, Math.floor(viewportHeight / rowHeight));
	switch (key) {
		case "ArrowDown":
			return 1;
		case "ArrowUp":
			return -1;
		case "PageDown":
			return page;
		case "PageUp":
			return -page;
		default:
			return 0;
	}
}

function revealSelection() {
	if (!listEl) return;

	const top = selectedIndex * rowHeight;
	const { scrollTop: openTop } = listEl;
	listEl.scrollTop += distanceInto({
		open: { top: openTop, bottom: openTop + viewportHeight },
		row: { top, bottom: top + rowHeight },
	});
	scrollTop = listEl.scrollTop;
}

function handleScroll(e: Event & { currentTarget: HTMLDivElement }) {
	syncScroll(e.currentTarget.scrollTop);
}
</script>

<Dialog variant="palette" {title} oncancel={cancel}>
	<!-- biome-ignore lint/a11y/useAriaActivedescendantWithTabindex: TextField renders a native input, which is tabbable already. -->
	<TextField
		variant="palette"
		bind:ref={inputEl}
		role="combobox"
		aria-expanded={matches.length > 0}
		aria-controls={listId}
		aria-autocomplete="list"
		aria-activedescendant={activeOption}
		aria-describedby={matches.length === 0 ? statusId : undefined}
		aria-label={label}
		{placeholder}
		value={query}
		oninput={handleInput}
		onkeydown={handleKeydown}
	/>

	<div
		bind:this={rowProbe}
		class="finder-row-probe absolute invisible"
		aria-hidden="true"
	></div>
	<div
		bind:this={listEl}
		id={listId}
		role="listbox"
		aria-label={listLabel}
		hidden={matches.length === 0}
		tabindex={-1}
		onscroll={handleScroll}
		class="finder-list flex-auto min-h-0 my-1 overflow-y-auto text-callout leading-normal"
	>
		<div aria-hidden="true" style:height={`${shown.start * rowHeight}px`}></div>
		{#each visible as entry, offset (keyOf(entry))}
			{@const index = shown.start + offset}
			<ListOption
				id={optionId(index)}
				tabindex={-1}
				selected={index === selectedIndex}
				aria-label={rowLabel(entry)}
				aria-posinset={index + 1}
				aria-setsize={matches.length}
				onclick={() => choose(entry)}
			>
				{@render row(entry)}
			</ListOption>
		{/each}
		<div
			aria-hidden="true"
			style:height={`${(matches.length - shown.end) * rowHeight}px`}
		></div>
	</div>
	{#if matches.length === 0}
		<div
			id={statusId}
			role="status"
			class="p-3 text-callout leading-normal text-text-muted"
		>
			{empty}
		</div>
	{/if}
</Dialog>

<style>
.finder-row-probe,
.finder-list {
	--finder-row-height: calc(
		var(--text-callout) *
		var(--leading-normal) +
		4 *
		var(--u)
	);
}

.finder-row-probe,
.finder-list :global([role="option"]) {
	height: var(--finder-row-height);
}

.finder-list {
	overflow-anchor: none;
}
</style>
