<script lang="ts">
import { tick } from "svelte";
import type { Thread } from "../../lib/command-replies.js";
import { type CodeText, codeText } from "../../lib/diff/code-copy.js";
import { plural } from "../../lib/plural.js";
import { rowsHolding, threadExcerpt } from "../../lib/review/thread-excerpt.js";
import LinkButton from "../../lib/ui/LinkButton.svelte";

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

const code: CodeText = (row) => {
	const line = shown[row];
	if (line?.kind === "gap") return;

	return line?.content;
};

async function toggle(control: HTMLElement) {
	open = !open;
	if (open) return;

	// Folding drops the lines above the reader, so the control comes back into
	// view to keep them on this card.
	await tick();
	control.scrollIntoView({ block: "nearest" });
}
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
			{#each shown as line, i (i)}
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
					<span class="diff-content select-text" data-code-line data-row={i}
						><span
							data-testid="excerpt-code"
							class="min-w-0 overflow-hidden text-ellipsis"
							>{#if line.spans.length > 0}
								{#each line.spans as span, j (j)}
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
			<p class="m-0 flex h-control items-center px-3 font-sans text-small">
				<LinkButton
					tone="accent"
					onclick={(event) => toggle(event.currentTarget)}
					>{open
						? "Show fewer lines"
						: `Show ${plural(linesPastCap, "more line")}`}</LinkButton
				>
			</p>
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
	overflow: hidden;
	color: var(--color-diff-text);
}
/* The line's break, drawn as a tab wider than the card. A selection that runs
   on past a line paints it to the excerpt's right edge, a blank line all the
   way across, and the cut keeps the ellipsis on the code before it. */
.line-end {
	flex: 1 1 0;
	min-width: 0;
	tab-size: var(--code-tab-stop);
}
.comment-card-diff-dim .diff-content {
	color: var(--color-text-subtle);
}
</style>
