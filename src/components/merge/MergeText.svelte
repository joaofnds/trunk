<script lang="ts">
import { trailingWhitespaceStart } from "../../lib/diff/invisibles.js";
import WhitespaceGlyphs from "../diff/WhitespaceGlyphs.svelte";
import MergeWhitespaceWindow, {
	MARKER_CHUNK,
} from "./MergeWhitespaceWindow.svelte";

const {
	text,
	showInvisibles,
	trailingStart,
}: {
	text: string;
	showInvisibles: boolean;
	trailingStart?: number;
} = $props();

function endsLine(end: number): boolean {
	const rest = /[ \t]*(?:\n|$)/y;
	rest.lastIndex = end;

	return rest.test(text);
}
</script>

{#snippet paint(start: number, end: number)}
	{@const piece = text.slice(start, end)}
	{#if trailingStart !== undefined}
		<WhitespaceGlyphs text={piece} trailingStart={trailingStart - start} />
	{:else}
		{@const lines = piece.split("\n")}
		{#each lines as line, index}
			{#if index > 0}
				{"\n"}
			{/if}<WhitespaceGlyphs
				text={line}
				trailingStart={index < lines.length - 1 || endsLine(end)
					? trailingWhitespaceStart(line)
					: line.length}
			/>
		{/each}
	{/if}
{/snippet}

{#if !showInvisibles}
	{text}
{:else if text.length > MARKER_CHUNK + 1}
	<MergeWhitespaceWindow {text} children={paint} />
{:else}
	{@render paint(0, text.length)}
{/if}
