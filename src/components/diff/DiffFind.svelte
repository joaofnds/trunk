<script lang="ts">
import { untrack } from "svelte";
import { type DiffMatch, findDiffMatches } from "../../lib/diff/diff-find.js";
import type { DiffNav } from "../../lib/diff/diff-nav.js";
import { FoundPlace } from "../../lib/found-place.svelte.js";
import SearchBar from "../SearchBar.svelte";

interface Props {
	source: DiffNav | null;
	subject: string;
	enabled: boolean;
	focusDiff: () => void;
}

let { source, subject, enabled, focusDiff }: Props = $props();
let open = $derived.by(() => {
	void subject;
	void enabled;
	return false;
});
let bar = $state<SearchBar | null>(null);
let previousFocus: HTMLElement | null = null;
const place = new FoundPlace<DiffMatch>((query) =>
	open && enabled && source ? findDiffMatches(source.searchRows(), query) : [],
);
const row = $derived(place.match?.row);
const side = $derived(place.match?.side);
const start = $derived(place.match?.start);
const end = $derived(place.match?.end);

export function currentMatch() {
	return place.match;
}

export function openFind() {
	if (!enabled) return;

	if (open) {
		bar?.focusQuery();
		return;
	}

	previousFocus =
		document.activeElement instanceof HTMLElement
			? document.activeElement
			: null;
	place.lookFor("");
	open = true;
}

$effect(() => {
	void side;
	void start;
	void end;
	if (row === undefined || !source?.isReady()) return;

	const target = source;
	const targetRow = row;
	untrack(() => target.revealSearchRow(targetRow, avoidCoveringMatch));
});

function avoidCoveringMatch(mark: HTMLElement) {
	bar?.avoidCovering(mark, mark.closest(".split-window"));
}

/** Stepping stays on a match that is alone, which the reader may have scrolled
 *  away from. */
function step(by: 1 | -1) {
	if (place.total === 1 && row !== undefined) {
		source?.revealSearchRow(row, avoidCoveringMatch);
	} else {
		place.step(by);
	}
}

export function closeFind(): boolean {
	if (!open) return false;

	open = false;
	if (previousFocus?.isConnected && previousFocus !== document.body) {
		previousFocus.focus({ preventScroll: true });
	} else {
		focusDiff();
	}
	previousFocus = null;
	return true;
}
</script>

{#if open && enabled}
	<SearchBar
		bind:this={bar}
		placeholder="Find in diff…"
		animate={false}
		query={place.query}
		currentIndex={place.index}
		totalMatches={place.total}
		searching={false}
		onquerychange={place.lookFor}
		onprev={() => step(-1)}
		onnext={() => step(1)}
		onclose={closeFind}
	/>
{/if}
