<script lang="ts">
import type { MergeResolution } from "../../lib/merge/merge-resolution.svelte.js";
import {
	MERGE_SIDE_NAME,
	type MergeSideRow,
} from "../../lib/merge/merge-side-rows.js";
import type { MergeSide } from "../../lib/merge/taken-lines.js";
import Button from "../../lib/ui/Button.svelte";
import Row from "../../lib/ui/Row.svelte";
import StatusPill from "../../lib/ui/StatusPill.svelte";
import StateGlyph from "../review/StateGlyph.svelte";
import TakeSideName from "./TakeSideName.svelte";

interface Props {
	side: MergeSide;
	row: MergeSideRow;
	first: boolean;
	resolution: MergeResolution;
	held: boolean;
	onshowbase: ((opener: HTMLElement) => void) | undefined;
}

const { side, row, first, resolution, held, onshowbase }: Props = $props();

const name = $derived(MERGE_SIDE_NAME[side]);
const region = $derived(row.regionIndex);
const progress = $derived(resolution.progress(side, region));
const all = $derived(progress.taken > 0 && progress.taken === progress.total);
const some = $derived(progress.taken > 0 && !all);

function toggle() {
	resolution.toggleSide(side, region);
}
</script>

<div class="conflict-header shrink-0 font-sans" data-testid="conflict-header">
	<Row
		variant="divider"
		{first}
		reveal="always"
		tone="muted"
		indent="var(--space-3)"
		data-conflict-header={region}
		aria-label="Take conflict {row.conflictNumber} from {name.long}"
		aria-pressed={some ? "mixed" : all}
		disabled={held}
		onclick={toggle}
	>
		{#snippet actions()}
			{#if onshowbase}
				<Button
					size="sm"
					variant="ghost"
					aria-label="Show merge base for conflict {row.conflictNumber}"
					tooltip="Show merge base"
					onclick={(event) => onshowbase(event.currentTarget)}
					>Base</Button
				>
			{/if}
			{#if all}
				<Button
					size="sm"
					variant="ghost"
					{held}
					aria-label="Remove {name.short} from conflict {row.conflictNumber}"
					onclick={toggle}
					>Remove</Button
				>
			{:else}
				<Button
					size="sm"
					variant={side === "ours" ? "accent" : "incoming"}
					{held}
					aria-label="{some
						? `Take Rest of ${name.short}`
						: `Take ${name.short}`} for conflict {row.conflictNumber}"
					onclick={toggle}
				>
					{#if some}
						Take Rest
					{:else}
						<span>Take<TakeSideName name={name.short} /></span>
					{/if}
				</Button>
			{/if}
		{/snippet}
		<!-- As tall as its first line, so a state with no room beside the name drops out of sight -->
		<span
			class="flex h-control-sm min-w-0 flex-wrap items-center gap-2 overflow-hidden"
		>
			<span
				class="inline-flex h-control-sm items-center whitespace-nowrap text-callout font-semibold text-text"
				>Conflict {row.conflictNumber}</span
			>
			{#if all}
				<StatusPill tone="done"><StateGlyph state="done" />Taken</StatusPill>
			{:else if some}
				<StatusPill tone="lane"
					><StateGlyph state="addressed" />{progress.taken} of
					{progress.total}
					lines</StatusPill
				>
			{:else if resolution.isUnresolved(region)}
				<StatusPill><StateGlyph state="open" />Unresolved</StatusPill>
			{:else}
				<StatusPill><StateGlyph state="open" />Not taken</StatusPill>
			{/if}
		</span>
	</Row>
</div>

<style>
/* One bar tall plus the rule it paints along its top, so the conflict's lines start below both */
.conflict-header {
	position: sticky;
	left: 0;
	z-index: 1;
	width: 100cqi;
	height: calc(var(--bar-h) + 1px);
}
</style>
