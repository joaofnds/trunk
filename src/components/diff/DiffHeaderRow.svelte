<script lang="ts">
// The bar over a file or over one of its hunks. It stays put while a wide file
// pans sideways, so its buttons never scroll out of reach.
import type { DiffRow } from "../../lib/diff/diff-rows.js";
import type { HunkLayoutProps } from "../../lib/diff/hunk-layout.js";
import DiffFileHeader from "./DiffFileHeader.svelte";
import HunkActions from "./HunkActions.svelte";
import HunkHeading from "./HunkHeading.svelte";

interface Props {
	item: Extract<DiffRow, { kind: "file-header" | "hunk-header" }>;
	view: HunkLayoutProps;
	/** Whether a jump just landed on the hunk. */
	lit: boolean;
}

let { item, view, lit }: Props = $props();
</script>

{#if item.kind === "file-header"}
	<div class="pan-pinned">
		<DiffFileHeader {item} ontoggle={view.onfilecollapsetoggle} />
	</div>
{:else}
	<fieldset
		class="hunk-toolbar pan-pinned"
		class:hunk-highlight={lit}
		aria-label="Actions for {item.header}"
	>
		<HunkHeading
			header={item.header}
			index={item.hunkIndex}
			context={view.context?.file.path === item.path ? view.context : undefined}
		/>
		<HunkActions
			place={item}
			diffKind={view.diffKind}
			selection={view.selection}
			takesComments={view.takesComments}
			isMerge={view.isMerge}
			commands={view.hunkCommands}
		/>
	</fieldset>
{/if}

<style>
.pan-pinned {
	position: sticky;
	left: 0;
	width: 100cqi;
}

/* The height is the declared token the row model computes offsets from, not
     whatever the button cluster happens to measure. */
.hunk-toolbar {
	background: color-mix(
		in oklch,
		var(--color-info) 6%,
		var(--color-surface-raised)
	);
	display: flex;
	min-inline-size: 0;
	align-items: center;
	gap: var(--space-2);
	padding-inline: var(--space-2);
	height: var(--diff-hunk-header-height);
	box-shadow: inset 0 -1px 0 var(--color-border);
	box-sizing: border-box;
	z-index: 1;
}

.hunk-highlight {
	animation: hunk-flash var(--diff-flash-duration) ease-out;
}
/* Under reduced motion the flash holds its colour and clears at once, so the
   place a jump landed is still marked. */
@media (prefers-reduced-motion: reduce) {
	.hunk-highlight {
		animation-timing-function: step-end;
	}
}
@keyframes hunk-flash {
	0% {
		background-color: var(--color-hunk-flash);
	}
	100% {
		background-color: transparent;
	}
}
</style>
