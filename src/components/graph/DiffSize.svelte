<script lang="ts">
import type { DiffStat } from "../../lib/command-replies.js";
import { diffBarShare } from "../../lib/diff/diff-stat.js";
import { COLUMN_PADDING_X } from "../../lib/graph/graph-constants.js";
import { plural } from "../../lib/plural.js";

interface Props {
	/** Undefined until it is worked out. */
	stat: DiffStat | undefined;
}

const { stat }: Props = $props();

const lines = $derived(stat ? stat.insertions + stat.deletions : 0);
const title = $derived(
	stat
		? `+${stat.insertions} −${stat.deletions}, ${plural(stat.files_changed, "file")} changed`
		: "",
);
</script>

<div
	data-testid="diff-stat"
	data-column="diff"
	class="flex-shrink-0 self-stretch flex items-center overflow-hidden"
	style:padding="0 {COLUMN_PADDING_X}px"
	data-tooltip={title}
>
	{#if stat && lines > 0}
		<!-- Each end segment rounds its own outer end, since WebKit does not
		     reliably clip a child's background to its container's radius. -->
		<div
			data-testid="diff-stat-bar"
			class="flex h-1 min-w-1 flex-shrink-0"
			style:width="{diffBarShare(lines) * 100}%"
		>
			{#if stat.insertions > 0}
				<span
					data-diff-seg="add"
					class="h-full min-w-px bg-diff-add {stat.deletions > 0
						? "rounded-l-full"
						: "rounded-full"}"
					style:flex-grow={stat.insertions}
				></span>
			{/if}
			{#if stat.deletions > 0}
				<span
					data-diff-seg="delete"
					class="h-full min-w-px bg-diff-delete {stat.insertions > 0
						? "rounded-r-full"
						: "rounded-full"}"
					style:flex-grow={stat.deletions}
				></span>
			{/if}
		</div>
	{:else if stat && stat.files_changed > 0}
		<!-- A binary file, a pure rename or a mode change has no lines to count. -->
		<span
			data-testid="diff-stat-neutral"
			class="h-1 w-1 flex-shrink-0 rounded-full bg-text-muted"
		></span>
	{:else if !stat}
		<span
			data-testid="diff-stat-placeholder"
			aria-hidden="true"
			class="flex-1 text-center text-small text-text-disabled"
			>—</span
		>
	{/if}
	{#if title}
		<span class="sr-only">{title}</span>
	{/if}
</div>
