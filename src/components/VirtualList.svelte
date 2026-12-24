<script lang="ts" generics="TItem">
import { type Snippet, untrack } from "svelte";
import type { Attachment } from "svelte/attachments";
import { distanceInto, rowsWithin } from "../lib/uniform-rows.js";

// A list whose rows are all one height, of which only those near the viewport
// are mounted.

/** How many rows are mounted past either edge of the viewport. */
const BUFFER_ROWS = 20;
/** How close to the last loaded row the mounted ones come before more load. */
const LOAD_AHEAD_ROWS = 50;

interface Props {
	items: readonly TItem[];
	/** The height the rows are styled at, and once they are measured the height
	 *  they take. The browser snaps rows to device pixels when zoomed, so over
	 *  thousands of rows the two drift apart. */
	rowHeight: number;
	renderItem: Snippet<[TItem, number]>;
	/** Drawn over the rows and scrolled with them. */
	overlay: Snippet<
		[contentHeight: number, mountedStart: number, mountedEnd: number]
	>;
	/** The narrowest the content lays out. A viewport narrower than this scrolls
	 *  sideways by the difference, and the content clips at its own width, so
	 *  nothing drawn wider, the overlay included, adds to that range. */
	minContentWidth: number;
	hasMore: boolean;
	onLoadMore: () => Promise<void>;
	/** The mounted rows, `end` exclusive. */
	onrangechange: (start: number, end: number) => void;
}

let {
	items,
	rowHeight = $bindable(),
	renderItem,
	overlay,
	minContentWidth,
	hasMore,
	onLoadMore,
	onrangechange,
}: Props = $props();

interface ViewportBox {
	/** The space the content gets: the viewport's height less its padding.
	 *  Counting the padding in would leave a list that fits with a scroll range
	 *  as long as the padding. */
	readonly contentHeight: number;
	readonly paddingTop: number;
	readonly paddingBottom: number;
}

let viewport: HTMLElement | undefined;
let scrollTop = $state(0);
let box = $state.raw<ViewportBox>({
	contentHeight: 0,
	paddingTop: 0,
	paddingBottom: 0,
});

const contentHeight = $derived(
	Math.max(box.contentHeight, items.length * rowHeight),
);
/** What the viewport shows, its padding included. */
const openHeight = $derived(
	box.contentHeight + box.paddingTop + box.paddingBottom,
);
/** The rows paint inside a surface that stays at the viewport, so the native
 *  scroller cannot carry them out of view before the next render. It spans the
 *  viewport's padding, which the rows scroll through. An unmeasured viewport
 *  gets a surface as tall as the content, which never sticks. */
const surfaceHeight = $derived(
	box.contentHeight === 0 ? contentHeight : Math.min(openHeight, contentHeight),
);
/** Where the surface's top edge falls in the content. The native bounce past
 *  either end is left out, since the scroller already moves the rows by it. */
const surfaceTop = $derived(
	Math.max(
		0,
		Math.min(scrollTop - box.paddingTop, contentHeight - surfaceHeight),
	),
);

const mounted = $derived(
	rowsWithin(
		{
			top: surfaceTop - BUFFER_ROWS * rowHeight,
			bottom: surfaceTop + openHeight + BUFFER_ROWS * rowHeight,
		},
		{ rowHeight, count: items.length },
	),
);
const start = $derived(mounted.start);
const end = $derived(mounted.end);
const mountedItems = $derived(items.slice(start, end));

$effect(() => {
	const range = [start, end] as const;
	untrack(() => onrangechange(...range));
});

/** Not reactive: the effect below reads and writes it, and would run itself
 *  again without end. */
let loadingMore = false;

// The reads stay above the guard so that every run subscribes to them. A run
// that returned before reading any would never run again, and paging would stop
// at whichever page was in flight.
$effect(() => {
	const nearsEnd = end >= items.length - LOAD_AHEAD_ROWS;
	if (!nearsEnd || !hasMore || loadingMore) return;

	loadingMore = true;
	void onLoadMore().finally(() => {
		loadingMore = false;
	});
});

const holdViewport: Attachment<HTMLElement> = (element) => {
	viewport = element;
	const measure = () => {
		const style = getComputedStyle(element);
		const paddingTop = Number.parseFloat(style.paddingTop) || 0;
		const paddingBottom = Number.parseFloat(style.paddingBottom) || 0;
		const height = element.clientHeight - paddingTop - paddingBottom;
		// A hidden tab's list measures nothing, and keeps the box it had.
		if (height > 0) box = { contentHeight: height, paddingTop, paddingBottom };
	};
	measure();

	const observer = new ResizeObserver(measure);
	observer.observe(element);
	return () => observer.disconnect();
};

const measureRows: Attachment<HTMLElement> = (rows) => {
	const observer = new ResizeObserver(() => {
		const height = rows.getBoundingClientRect().height;
		if (height > 0) rowHeight = height / rows.childElementCount;
	});
	observer.observe(rows);
	return () => observer.disconnect();
};

/** Scrolls the least distance that shows the whole row. */
export function reveal(index: number): void {
	if (!viewport) return;

	const top = viewport.scrollTop;
	const distance = distanceInto({
		open: { top, bottom: top + box.contentHeight },
		row: { top: index * rowHeight, bottom: (index + 1) * rowHeight },
	});
	viewport.scrollTo({ top: top + distance });
}
</script>

<!--
    DOM structure:
    1. Container - Overall boundary
    2. Viewport - Scrollable area
    3. Content - Full height container, which sets the scroll extent
    4. Surface - Sticky, viewport-tall clip that stays in view while scrolling
    5. Document - Offset by the scroll position the list last read (+ overlay)
    6. Items - The mounted rows, placed at their offset in the document
-->
<div class="virtual-list-container">
	<div
		class="virtual-list-viewport"
		{@attach holdViewport}
		onscroll={(e) => (scrollTop = e.currentTarget.scrollTop)}
	>
		<div
			class="virtual-list-content"
			style:height="{contentHeight}px"
			style:min-width="{minContentWidth}px"
		>
			<div
				class="virtual-list-surface sticky w-full overflow-clip"
				style:top="{-box.paddingTop}px"
				style:height="{surfaceHeight}px"
			>
				<div
					class="virtual-list-document absolute left-0 w-full"
					style:top="{-surfaceTop}px"
					style:height="{contentHeight}px"
				>
					{@render overlay(contentHeight, start, end)}
					<div
						class="virtual-list-items"
						style:top="{Math.round(start * rowHeight)}px"
						{@attach measureRows}
					>
						{#each mountedItems as item, offset (start + offset)}
							<div data-original-index={start + offset}>
								{@render renderItem(item, start + offset)}
							</div>
						{/each}
					</div>
				</div>
			</div>
		</div>
	</div>
</div>

<style>
.virtual-list-container {
	position: relative;
	width: 100%;
	height: 100%;
	overflow: hidden;
}

.virtual-list-viewport {
	position: absolute;
	top: 0;
	left: 0;
	right: 0;
	bottom: 0;
	overflow-x: auto;
	overflow-y: scroll;
	overflow-anchor: none;
}

.virtual-list-content {
	position: relative;
	width: 100%;
	min-height: 100%;
	overflow-x: clip;
}

.virtual-list-items {
	position: absolute;
	width: 100%;
	left: 0;
}
</style>
