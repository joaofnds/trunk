<script lang="ts">
import Check from "@lucide/svelte/icons/check";
import CircleX from "@lucide/svelte/icons/circle-x";
import Plus from "@lucide/svelte/icons/plus";
import type { Snippet } from "svelte";
import type { MergeResolution } from "../../lib/merge/merge-resolution.svelte.js";
import type {
	MergeSideRow,
	SideLine,
} from "../../lib/merge/merge-side-rows.js";
import GutterGrip from "../../lib/ui/GutterGrip.svelte";
import MergeLineNumber from "./MergeLineNumber.svelte";

interface Props {
	row: MergeSideRow;
	line: SideLine;
	resolution: MergeResolution;
	disabled: boolean;
	children: Snippet;
}

const { row, line, resolution, disabled, children }: Props = $props();

const taken = $derived(resolution.taken.has(line));

function press(event: MouseEvent) {
	// A key press that activates the control carries the modifiers held for
	// something else.
	const pointer = event.detail > 0;
	resolution.toggleLine(line, pointer && event.shiftKey);
}
</script>

<div
	class="merge-line shrink-0 flex min-w-0"
	data-conflict={row.regionIdx}
	data-taken={taken || undefined}
	style:height="{row.height}px"
>
	<div class="gutter sticky left-0 z-1 flex">
		<GutterGrip
			aria-pressed={taken}
			aria-label={`${line.lineNum} ${line.text}`}
			tooltip={taken
				? "Remove this line from Output"
				: "Take this line into Output"}
			{disabled}
			onclick={press}
		>
			<MergeLineNumber number={line.lineNum} />
			<span class="w-5 shrink-0 flex justify-center">
				{#if taken}
					<span class="at-rest"><Check size={14} class="text-success" /></span>
					<span class="in-hand"><CircleX size={14} class="text-danger" /></span>
				{:else}
					<span class="in-hand"
						><Plus size={14} class="text-text-muted" /></span
					>
				{/if}
			</span>
		</GutterGrip>
	</div>
	{@render children()}
</div>

<style>
.merge-line {
	background: var(--merge-line-faint);
}
.merge-line[data-taken] {
	background: var(--merge-line-bg);
}

.gutter {
	background-color: var(--color-bg);
	background-image: linear-gradient(
		var(--merge-line-faint),
		var(--merge-line-faint)
	);
	box-shadow: inset 4px 0 var(--merge-rail-faint);
}
.merge-line[data-taken] .gutter {
	background-image: linear-gradient(var(--merge-line-bg), var(--merge-line-bg));
	box-shadow: inset 4px 0 var(--merge-source);
}

.gutter:not(:hover, :focus-within) .in-hand,
.gutter:is(:hover, :focus-within) .at-rest {
	display: none;
}
</style>
