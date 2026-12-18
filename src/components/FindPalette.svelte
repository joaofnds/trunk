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
	/** What sits under the list, such as a way to widen the search. It is
	 *  handed a function that moves the keys back into the search field. */
	footer?: Snippet<[() => void]>;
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
	footer,
	onchoose,
	oncancel,
}: Props = $props();

const FOOTER =
	"flex min-h-bar shrink-0 items-center gap-2 border-t border-border px-3 py-1 text-small text-text-muted";

const listId = `find-palette-list-${crypto.randomUUID()}`;
const statusId = `${listId}-status`;
let query = $state("");
let selectedIndex = $state(0);
let rowHeight = $state(0);
let viewportHeight = $state(0);
let scrollTop = $state(0);
let inputEl = $state<HTMLInputElement | null>(null);
let listEl: HTMLDivElement | undefined;
let rowProbe: HTMLDivElement | undefined;

function focusSearch() {
	inputEl?.focus({ preventScroll: true });
}

onMount(() => {
	const list = listEl;
	const probe = rowProbe;
	if (!inputEl || !list || !probe) return;

	focusSearch();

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
const shown = $derived.by(() => {
	if (rowHeight === 0 || matches.length === 0) return { start: 0, end: 0 };

	const start = Math.min(
		matches.length - 1,
		Math.max(0, Math.floor((viewportTop - viewportHeight) / rowHeight)),
	);
	const end = Math.min(
		matches.length,
		Math.max(
			start + 1,
			Math.ceil((viewportTop + 2 * viewportHeight) / rowHeight),
		),
	);

	return { start, end };
});
const visible = $derived(matches.slice(shown.start, shown.end));
const activeOption = $derived(
	selectedIndex >= shown.start && selectedIndex < shown.end
		? optionId(selectedIndex)
		: undefined,
);

function optionId(index: number): string {
	return `${listId}-option-${index}`;
}

function handleInput(e: Event) {
	query = (e.currentTarget as HTMLInputElement).value;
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

	if (!listEl || rowHeight === 0 || matches.length === 0) return;

	const page = Math.max(1, Math.floor(viewportHeight / rowHeight));
	let step: number;
	switch (e.key) {
		case "ArrowDown":
			step = 1;
			break;
		case "ArrowUp":
			step = -1;
			break;
		case "PageDown":
			step = page;
			break;
		case "PageUp":
			step = -page;
			break;
		default:
			return;
	}

	e.preventDefault();
	selectedIndex = Math.max(
		0,
		Math.min(selectedIndex + step, matches.length - 1),
	);

	const top = selectedIndex * rowHeight;
	const bottom = top + rowHeight;
	if (top < listEl.scrollTop) {
		listEl.scrollTop = top;
	} else if (bottom > listEl.scrollTop + viewportHeight) {
		listEl.scrollTop = bottom - viewportHeight;
	}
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
	{#if footer}
		<div class={FOOTER}>{@render footer(focusSearch)}</div>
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
