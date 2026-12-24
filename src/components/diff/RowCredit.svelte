<script lang="ts">
import type { LineAuthor } from "../../lib/history/line-author.js";
import type { LineCredit } from "../../lib/history/line-credit.svelte.js";
import { DIFF_ROW_FONT } from "../../lib/row-metrics.js";
import CreditLink from "./CreditLink.svelte";

interface Props {
	credit: LineCredit;
	/** The row of the reader's line, or null while no row has room for its name. */
	row: HTMLElement | null;
	/** The place of every row's top, which moves whenever a row does. */
	rowTops: ArrayLike<number>;
	/** How far the name ends from the right edge of the pane. */
	end: string;
	onopen: (author: LineAuthor) => void;
	onbefore?: (author: LineAuthor) => void;
}

let { credit, row, rowTops, end, onopen, onbefore }: Props = $props();

let track = $state<HTMLElement | null>(null);
let box = $state<HTMLElement | null>(null);
let top = $state(0);
let roomy = $state(false);

/** Whether `mark` moved onto `drawn` stays inside it, clear of its code. */
function fits(mark: HTMLElement, drawn: HTMLElement): boolean {
	const code = drawn.querySelector("[data-code-line]");
	if (!code) return false;

	const area = mark.getBoundingClientRect();
	const line = drawn.getBoundingClientRect();
	const range = code.ownerDocument.createRange();
	range.selectNodeContents(code);
	// The line's break mark runs past every window's edge, so it is always under the credit.
	const breakMark = code.querySelector(".line-end");
	if (breakMark) range.setEndBefore(breakMark);

	return (
		area.left >= line.left &&
		!Array.from(range.getClientRects()).some(
			(text) =>
				text.right > area.left &&
				text.left < area.right &&
				text.bottom > line.top &&
				text.top < line.top + area.height,
		)
	);
}

$effect(() => {
	const surface = track?.closest("[data-code-selection]");
	if (!track || !box || !surface) return;

	void credit.answer;
	void rowTops;
	void end;
	const [origin, mark, line] = [track, box, row];
	function place() {
		roomy = line !== null && fits(mark, line);
		if (line !== null)
			top =
				line.getBoundingClientRect().top - origin.getBoundingClientRect().top;
	}

	// The split view pans its code after the scroll event, so measuring during
	// the event reads where the code was.
	let frame = 0;
	function placeOnNextFrame() {
		cancelAnimationFrame(frame);
		frame = requestAnimationFrame(place);
	}

	place();
	const resized = new ResizeObserver(place);
	resized.observe(mark);
	resized.observe(surface);
	window.addEventListener("scroll", placeOnNextFrame, {
		capture: true,
		passive: true,
	});
	return () => {
		resized.disconnect();
		window.removeEventListener("scroll", placeOnNextFrame, { capture: true });
		cancelAnimationFrame(frame);
	};
});
</script>

<div
	class="row-credit-track"
	style:right={end}
	style:line-height={DIFF_ROW_FONT.lineHeight}
	bind:this={track}
>
	<div
		class="row-credit"
		class:roomy
		style:transform="translateY({top}px)"
		bind:this={box}
	>
		<CreditLink
			answer={credit.answer}
			{onopen}
			{onbefore}
			onretry={() => credit.retry()}
		/>
	</div>
</div>

<style>
/* Any width here changes the code's scroll width. */
.row-credit-track {
	position: sticky;
	align-self: flex-start;
	width: 0;
	height: 0;
	margin-left: auto;
}

/* Hidden by visibility, never display, since it measures its own box. It keeps
   a layer of its own because WebKit, erasing a name drawn on the code's layer,
   leaves dark lines across a selection where a zoomed row ends between two
   pixels. */
.row-credit {
	will-change: transform;
	position: absolute;
	top: 0;
	right: 0;
	display: flex;
	align-items: center;
	height: 1lh;
	max-width: 40ch;
	padding-left: var(--space-6);
	font-family: var(--font-sans);
	font-size: var(--text-small);
	white-space: nowrap;
	visibility: hidden;
	user-select: none;
}
.row-credit.roomy {
	visibility: inherit;
}
/* A drag over the code reaches the line under the name. */
:global([data-code-selection]:active) .row-credit:not(:active) {
	pointer-events: none;
}
</style>
