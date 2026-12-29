<script lang="ts" generics="T">
import { onMount, type Snippet } from "svelte";
import { ListSearch } from "../lib/list-search.svelte.js";
import Dialog from "../lib/ui/Dialog.svelte";
import ListMessage from "../lib/ui/ListMessage.svelte";
import ListOption from "../lib/ui/ListOption.svelte";
import PaletteField from "../lib/ui/PaletteField.svelte";
import { distanceInto, rowsWithin } from "../lib/uniform-rows.js";

interface Props {
	title: string;
	label: string;
	placeholder: string;
	listLabel: string;
	find: (query: string) => readonly T[];
	keyOf: (entry: T) => unknown;
	empty: string;
	rowLabel: (entry: T) => string;
	row: Snippet<[T]>;
	onchoose: (entry: T) => void;
	oncancel: () => void;
}

const {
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
const search = new ListSearch(() => {
	if (listElement) listElement.scrollTop = 0;
	scrollTop = 0;
});
let rowHeight = $state(0);
let viewportHeight = $state(0);
let scrollTop = $state(0);
let inputElement = $state<HTMLInputElement | null>(null);
let listElement: HTMLDivElement | undefined;
let rowProbe: HTMLDivElement | undefined;

onMount(() => {
	const list = listElement;
	const probe = rowProbe;
	if (!inputElement || !list || !probe) return;

	inputElement.focus({ preventScroll: true });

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

const matches = $derived(find(search.text));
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
	search.marked >= shown.start && search.marked < shown.end
		? optionId(search.marked)
		: undefined,
);

function optionId(index: number): string {
	return `${listId}-option-${index}`;
}

function cancel(event: Event) {
	event.preventDefault();
	inputElement?.closest("dialog")?.close();
	oncancel();
}

function choose(entry: T) {
	inputElement?.closest("dialog")?.close();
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

	if (search.marked < firstVisible) {
		search.marked = hasWholeRow ? firstWhole : firstVisible;
	} else if (search.marked > lastVisible) {
		search.marked = hasWholeRow ? lastWhole : lastVisible;
	}
}

function syncScroll(top: number) {
	if (scrollTop === top) return;

	scrollTop = top;
	keepSelectionVisible();
}

function handleKeydown(event: KeyboardEvent) {
	if (event.key === "Escape") {
		event.stopPropagation();
		cancel(event);
		return;
	}

	if (listElement) syncScroll(listElement.scrollTop);

	if (event.key === "Enter") {
		event.preventDefault();
		const chosen = matches[search.marked];
		if (chosen) choose(chosen);
		return;
	}

	if (rowHeight === 0 || matches.length === 0) return;

	const step = stepOf(event.key);
	if (step === 0) return;

	event.preventDefault();
	search.marked = Math.max(
		0,
		Math.min(search.marked + step, matches.length - 1),
	);
	revealSelection();
}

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
	if (!listElement) return;

	const top = search.marked * rowHeight;
	const openTop = listElement.scrollTop;
	listElement.scrollTop += distanceInto({
		open: { top: openTop, bottom: openTop + viewportHeight },
		row: { top, bottom: top + rowHeight },
	});
	scrollTop = listElement.scrollTop;
}

function handleScroll(event: Event & { currentTarget: HTMLDivElement }) {
	syncScroll(event.currentTarget.scrollTop);
}
</script>

<Dialog variant="palette" {title} oncancel={cancel}>
	<PaletteField
		{search}
		list={{ id: listId, open: matches.length > 0, active: activeOption }}
		bind:ref={inputElement}
		aria-describedby={matches.length === 0 ? statusId : undefined}
		aria-label={label}
		{placeholder}
		onkeydown={handleKeydown}
	/>

	<div
		bind:this={rowProbe}
		data-testid="row-probe"
		class="finder-row-probe absolute invisible"
		aria-hidden="true"
	></div>
	<div
		bind:this={listElement}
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
				selected={index === search.marked}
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
	<ListMessage
		id={statusId}
		children={matches.length === 0 ? nothingFound : undefined}
	/>
</Dialog>

{#snippet nothingFound()}
	{empty}
{/snippet}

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
