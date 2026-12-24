<script lang="ts">
// A line of a layout with one column, beside who last changed it where the
// blame column shows.
import type { Snippet } from "svelte";
import type { InlineDiff } from "../../lib/diff/diff-layout.svelte.js";
import type { DiffRow } from "../../lib/diff/diff-rows.js";
import type { LineGrip } from "../../lib/diff/line-grip.js";
import type { LineMark } from "../../lib/diff/line-mark.js";
import BlameCell from "./BlameCell.svelte";
import CodeLine, { type LineNumber } from "./CodeLine.svelte";

interface Props {
	layout: InlineDiff;
	item: Extract<DiffRow, { kind: "line" }>;
	index: number;
	/** Null where a press on the line's number selects nothing. */
	grip: LineGrip | null;
	mark: LineMark;
	/** The selection's actions, on the line that holds them. */
	actions: Snippet | undefined;
	/** Whether the line is lit as part of the run a jump landed on. */
	lit?: boolean;
}

let { layout, item, index, grip, mark, actions, lit = false }: Props = $props();

const given = $derived(layout.given);
const numbers = $derived.by((): LineNumber[] => {
	const { old_lineno, new_lineno } = item.line;

	return layout.numberColumns() === 1
		? [{ column: "Old New", value: new_lineno }]
		: [
				{ column: "Old", value: old_lineno },
				{ column: "New", value: new_lineno },
			];
});
</script>

{#snippet code()}
	<CodeLine
		{layout}
		row={index}
		place={item}
		line={item.line}
		marker={item.marker}
		{numbers}
		{grip}
		{mark}
		{actions}
		{lit}
	/>
{/snippet}

{#if given.authors.blame?.file}
	<div class="blamed-row">
		<BlameCell
			column={given.authors.blame}
			cell={layout.blameAt(index)}
			names="full"
			atTop={index === layout.topRow}
			width={layout.view.blameW}
			onopen={given.authors.open}
			onbefore={given.authors.openBefore}
		/>
		{@render code()}
	</div>
{:else}
	{@render code()}
{/if}

<style>
/* The blame column sits outside the line's change rail, which stays against
   the line's numbers and code. */
.blamed-row {
	display: grid;
	grid-template-columns: auto minmax(0, 1fr);
}
</style>
