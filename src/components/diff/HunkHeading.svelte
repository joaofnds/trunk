<script lang="ts">
import ArrowUpFromLine from "@lucide/svelte/icons/arrow-up-from-line";
import FoldVertical from "@lucide/svelte/icons/fold-vertical";
import type { HunkContext } from "../../lib/diff/hunk-context.svelte.js";
import { plural } from "../../lib/plural.js";
import Button from "../../lib/ui/Button.svelte";

interface Props {
	header: string;
	index: number;
	context: HunkContext | undefined;
}

let { header, index, context }: Props = $props();

const gap = $derived(context?.controls(index));
const range = $derived(header.match(/^@@ [^@]+ @@/)?.[0] ?? header);
const scope = $derived(header.slice(range.length).trim());
</script>

{#if gap && context && (gap.more || gap.shown)}
	{@const collapse = "Collapse unchanged lines"}
	{@const label = gap.more
		? `Show ${plural(gap.more, "unchanged line")} above`
		: collapse}
	<Button
		size="sm"
		compactHeader
		variant="ghost"
		icon={!gap.more}
		aria-label={label}
		tooltip={label}
		busy={gap.busy}
		aria-disabled={gap.disabled && !gap.busy}
		onclick={() =>
			gap.more ? context?.reveal(index) : context?.collapse(index)}
	>
		{#if gap.more}
			{#if !gap.busy}
				<ArrowUpFromLine size={14} aria-hidden="true" />
			{/if}
			{gap.more}
		{:else}
			<FoldVertical size={14} aria-hidden="true" />
		{/if}
	</Button>
	{#if gap.more && gap.shown}
		<Button
			size="sm"
			compactHeader
			variant="ghost"
			icon
			aria-label={collapse}
			tooltip={collapse}
			onclick={() => context?.collapse(index)}
		>
			<FoldVertical size={14} aria-hidden="true" />
		</Button>
	{/if}
{/if}
<span class="hunk-header-text" data-tooltip={header}
	>{range}{#if scope}
		<span class="scope">{" "}{scope}</span>
	{/if}</span
>

<style>
.hunk-header-text {
	flex: 1;
	min-width: 0;
	overflow: hidden;
	text-overflow: ellipsis;
	white-space: nowrap;
	color: var(--color-text);
	font-size: var(--text-small);
	font-family: var(--font-mono);
}
.scope {
	color: var(--color-text-muted);
	margin-inline-start: var(--space-1);
}
</style>
