<script lang="ts">
import {
	COLUMN_PADDING_X,
	TABLE_INSET_X,
} from "../../lib/graph/graph-constants.js";
import type { RebaseColumns } from "../../lib/rebase/rebase-columns.svelte.js";
import Splitter from "../../lib/ui/Splitter.svelte";

const { columns }: { columns: RebaseColumns } = $props();

let header: HTMLElement;

function openMenu(event: MouseEvent) {
	if (!(event.target instanceof Node) || !header.contains(event.target)) return;

	event.preventDefault();
	void columns.openMenu(event);
}
</script>

<svelte:document oncontextmenu={openMenu} />

<div
	bind:this={header}
	class="grid h-bar shrink-0 items-center bg-surface text-callout font-semibold text-text shadow-hairline"
	style:padding-inline="{TABLE_INSET_X}px"
	style:grid-template-columns={columns.tracks}
>
	<div style:padding="0 {COLUMN_PADDING_X}px">Action</div>
	<div style:padding="0 {COLUMN_PADDING_X}px">Message</div>
	{#each columns.shown as { column, label } (column)}
		<div
			class="relative flex h-full items-center"
			style:padding="0 {COLUMN_PADDING_X}px"
		>
			{label}
			<Splitter
				variant="column-leading"
				aria-label="Resize {label} column"
				value={columns.width(column)}
				min={columns.floor(column)}
				max={columns.ceiling(column)}
				onstep={(delta) => columns.step(column, delta)}
				onmousedown={(press) => columns.drag(column, press)}
			/>
		</div>
	{/each}
</div>
