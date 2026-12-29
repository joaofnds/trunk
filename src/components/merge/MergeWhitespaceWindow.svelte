<script module lang="ts">
import type { Snippet } from "svelte";
import type { Attachment } from "svelte/attachments";
import { isTrailSurrogate } from "../../lib/display-columns.js";

export const MARKER_CHUNK = 512;
const FANOUT = 32;
const subscribers = new WeakMap<Element, (visible: boolean) => void>();
let observer: IntersectionObserver | undefined;

interface Chunk {
	readonly start: number;
	readonly end: number;
}
</script>

<script lang="ts">
const {
	text,
	children,
}: { text: string; children: Snippet<[number, number]> } = $props();

// Offscreen chunks stay plain text so the browser lays out the same tabs,
// bidi text and soft breaks. One observer serves every merge pane.
const visible = $state<Record<number, boolean>>({});

function watch(key: number): Attachment<HTMLElement> {
	return (node) => {
		observer ??= new IntersectionObserver((entries) => {
			for (const entry of entries) {
				subscribers.get(entry.target)?.(entry.isIntersecting);
			}
		});
		subscribers.set(node, (show) => {
			visible[key] = show;
		});
		observer.observe(node);

		return () => {
			observer?.unobserve(node);
			subscribers.delete(node);
			delete visible[key];
		};
	};
}

function split(from: number, end: number): Chunk[] {
	const size = Math.max(MARKER_CHUNK, Math.ceil((end - from) / FANOUT));

	const result: Chunk[] = [];
	let start = from;
	for (let at = from + size; at < end; at += size) {
		const splitsACharacter = isTrailSurrogate(text.charCodeAt(at));
		const boundary = splitsACharacter ? at + 1 : at;
		if (boundary >= end) break;

		result.push({ start, end: boundary });
		start = boundary;
	}
	result.push({ start, end });

	return result;
}
</script>

{#snippet chunks(from: number, to: number, parent: number)}
	{#each split(from, to) as { start, end }, index}
		{@const key = parent * FANOUT + index + 1}
		<span {@attach watch(key)}
			>{#if !visible[key]}
				{text.slice(start, end)}
			{:else if end - start > MARKER_CHUNK + 1}
				{@render chunks(start, end, key)}
			{:else}
				{@render children(start, end)}
			{/if}</span
		>
	{/each}
{/snippet}

{@render chunks(0, text.length, 0)}
