<script lang="ts">
import type { LineAuthor } from "../../lib/line-author.js";
import type { LineCredit } from "../../lib/line-credit.svelte.js";
import CreditLink from "./CreditLink.svelte";

interface Props {
	credit: LineCredit;
	onopen: (author: LineAuthor) => void;
	onbefore?: (author: LineAuthor) => void;
}

let { credit, onopen, onbefore }: Props = $props();

let track = $state<HTMLElement | null>(null);
let box = $state<HTMLElement | null>(null);
let roomy = $state(false);
const row = {};

/** Whether any of the code beside the credit is drawn where the credit is. */
function codeUnder(mark: HTMLElement, code: Element): boolean {
	const area = mark.getBoundingClientRect();
	const range = code.ownerDocument.createRange();
	range.selectNodeContents(code);
	// The line's break mark runs past every window's edge, so it is always under the credit.
	const breakMark = code.querySelector(".line-end");
	if (breakMark) range.setEndBefore(breakMark);

	return Array.from(range.getClientRects()).some(
		(text) =>
			text.right > area.left &&
			text.left < area.right &&
			text.bottom > area.top &&
			text.top < area.bottom,
	);
}

$effect(() => {
	const shown = box;
	const code = track?.parentElement?.querySelector("[data-code-line]");
	const surface = track?.closest("[data-code-selection]");
	if (!shown || !code || !surface) return;

	void credit.answer;
	function place() {
		if (!shown || !code) return;

		roomy = !codeUnder(shown, code);
		credit.drawInRow(row, roomy);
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
	resized.observe(shown);
	resized.observe(surface);
	window.addEventListener("scroll", placeOnNextFrame, {
		capture: true,
		passive: true,
	});
	return () => {
		resized.disconnect();
		window.removeEventListener("scroll", placeOnNextFrame, { capture: true });
		cancelAnimationFrame(frame);
		credit.drawInRow(row, false);
	};
});
</script>

<div class="row-credit-track" bind:this={track}>
	<div class="row-credit" class:roomy bind:this={box}>
		<CreditLink
			answer={credit.answer}
			{onopen}
			{onbefore}
			onretry={() => credit.retry()}
		/>
	</div>
</div>

<style>
/* Any width or height here changes the row's scroll width or height. */
.row-credit-track {
	position: sticky;
	right: var(--space-2);
	align-self: flex-start;
	width: 0;
	height: 0;
	margin-left: auto;
}

/* Hidden by visibility, never display, since it measures its own box. */
.row-credit {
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
	visibility: visible;
}
</style>
