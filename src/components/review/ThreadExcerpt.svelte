<script lang="ts">
import type { Thread } from "../../lib/command-replies.js";
import { type CodeText, codeText } from "../../lib/diff/code-surface.js";
import { selectionBand } from "../../lib/diff/selection-band.svelte.js";
import { plural } from "../../lib/plural.js";
import { rowsHolding, threadExcerpt } from "../../lib/review/thread-excerpt.js";
import ShowMore from "../../lib/ui/ShowMore.svelte";

interface Props {
	thread: Thread;
	dimmed: boolean;
	open: boolean;
}

let { thread, dimmed, open = $bindable() }: Props = $props();

const CAP = 10;
const lines = $derived(threadExcerpt(thread));
const cut = $derived(rowsHolding(lines, CAP));
const linesPastCap = $derived(
	lines.slice(cut).filter((line) => line.kind !== "gap").length,
);
const shown = $derived(open ? lines : lines.slice(0, cut));

const code: CodeText = () =>
	shown.map((line) => (line.kind === "gap" ? undefined : line.content));
</script>

{#if lines.length > 0}
	<div
		data-testid="excerpt"
		class="font-mono text-small leading-code bg-bg shadow-hairline"
		data-code-selection
		{@attach codeText(code)}
		class:comment-card-diff-dim={dimmed}
	>
		<div class="py-1">
			{#each shown as line, index (index)}
				<div
					data-testid="excerpt-line"
					class={[
						`diff-line diff-line-${line.kind}`,
						line.kind === "add" && "bg-diff-add-bg",
						line.kind === "del" && "bg-diff-delete-bg",
					]}
				>
					<span
						data-testid="excerpt-number"
						class="pr-2 text-right text-text-subtle select-none"
						>{line.number ?? ""}</span
					>
					<span class="diff-gutter text-text-subtle select-none"
						>{line.gutter}</span
					>
					<span
						class="diff-content cursor-text"
						data-code-line
						data-row={index}
						{@attach selectionBand(index)}
						><span
							data-testid="excerpt-code"
							class="min-w-0 overflow-clip text-ellipsis"
							>{#if line.spans.length > 0}
								{#each line.spans as span, spanIndex (spanIndex)}
									<span class={span.syntax_class}
										>{line.content.slice(span.start, span.end)}</span
									>
								{/each}
							{:else}
								{line.content}
							{/if}</span
						><span class="line-end" data-line-end aria-hidden="true"
							>{"\t"}</span
						></span
					>
				</div>
			{/each}
		</div>
		{#if linesPastCap > 0}
			<div class="flex h-control items-center px-3 font-sans">
				<ShowMore
					bind:open
					more={`Show ${plural(linesPastCap, "more line")}`}
					less="Show fewer lines"
				/>
			</div>
		{/if}
	</div>
{/if}

<style>
.diff-line {
	display: grid;
	grid-template-columns: calc(10 * var(--u)) calc(3 * var(--u)) minmax(0, 1fr);
}
.diff-line-add .diff-gutter {
	color: var(--color-diff-add);
}
.diff-line-del .diff-gutter {
	color: var(--color-diff-delete);
}
.diff-content {
	display: flex;
	padding-right: var(--space-3);
	white-space: pre;
	overflow: clip;
	color: var(--color-diff-text);
}
/* The line's break, drawn as a tab wider than the card, so that a press
   anywhere beside the text lands before the break rather than after it. The cut
   keeps the ellipsis on the code before it. */
.line-end {
	flex: 1 1 0;
	min-width: 0;
	tab-size: var(--code-tab-stop);
}
.comment-card-diff-dim .diff-content {
	color: var(--color-text-subtle);
}
</style>
