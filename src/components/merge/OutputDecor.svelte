<script lang="ts">
import ChevronLeft from "@lucide/svelte/icons/chevron-left";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import type { OutputSeam } from "../../lib/merge/merge-output.js";
import type { OutputLines } from "../../lib/merge/merge-output-lines.svelte.js";

interface Props {
	lines: OutputLines;
	seams: readonly OutputSeam[];
	scrollTop: number;
}

let { lines, seams, scrollTop }: Props = $props();

const numbered = $derived(lines.painted !== null);
</script>

<div
	aria-hidden="true"
	class="pointer-events-none overflow-hidden pt-1 select-none"
>
	<div class="relative" style:transform="translateY({-scrollTop}px)">
		{#each lines.heights as height, i}
			{@const source = lines.sources?.[i] ?? null}
			<div
				class="output-line flex"
				class:from-current={source === "ours"}
				class:from-incoming={source === "theirs"}
				data-source={source}
				style:height="{height}px"
			>
				<span class="gutter flex text-text-muted"
					><span class="number pr-2 text-right">{i + 1}</span
					><span class="mark"
						>{#if source === "ours"}
							<ChevronLeft size={12} />
						{:else if source === "theirs"}
							<ChevronRight size={12} />
						{/if}</span
					></span
				>
			</div>
		{/each}
		{#each seams as seam (seam.region)}
			<div
				class="seam absolute right-0 left-0 h-px bg-warning"
				class:past-gutter={numbered}
				data-seam={seam.region}
				style:top="{lines.seamTops.get(seam.region)}px"
			></div>
		{/each}
	</div>
</div>

<style>
.gutter {
	width: var(--output-gutter);
	flex: none;
}
.number {
	width: calc(10 * var(--u));
}
.mark {
	width: calc(5 * var(--u));
	text-align: center;
	color: var(--output-source);
}
.mark :global(svg) {
	display: inline;
	vertical-align: middle;
}
.from-current {
	--output-source: var(--color-merge-current);
	background: var(--color-merge-current-line);
}
.from-incoming {
	--output-source: var(--color-merge-incoming);
	background: var(--color-merge-incoming-line);
}
.from-current .gutter,
.from-incoming .gutter {
	box-shadow: inset 4px 0 var(--output-source);
}
.seam.past-gutter {
	left: var(--output-gutter);
}
</style>
