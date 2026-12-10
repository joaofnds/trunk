<script lang="ts" module>
export type FoldInset = "thread" | "range" | "group" | "file";
</script>

<script lang="ts">
// The bar over something that folds: its whole background is the target that
// folds it, and the chevron is the keyboard's way to the same toggle, so the
// background is hidden from assistive tech. What the bar holds lets a press
// through to the background unless it is a control itself, which takes
// `pointer-events-auto`.

import type { Snippet } from "svelte";
import Button from "../../lib/ui/Button.svelte";
import FoldChevron from "../../lib/ui/FoldChevron.svelte";
import HitArea from "../../lib/ui/HitArea.svelte";

interface Props {
	collapsed: boolean;
	/** What the bar folds, named in the toggle's label. */
	noun: string;
	/** How far the content sits in from the bar's edges. */
	inset: FoldInset;
	ontoggle: () => void;
	/** Drawn before the chevron. */
	lead?: Snippet;
	children: Snippet;
}

let { collapsed, noun, inset, ontoggle, lead, children }: Props = $props();

const INSETS: Record<FoldInset, string> = {
	thread: "min-h-control flex-wrap gap-y-0 px-1",
	range: "min-h-control flex-wrap content-center gap-x-1 gap-y-1 px-2 py-1",
	group: "px-4",
	file: "",
};

const label = $derived(`${collapsed ? "Expand" : "Collapse"} ${noun}`);
</script>

<div class="fold-bar min-w-0 flex-1" class:range-bar={inset === "range"}>
	<HitArea
		data-fold-hit-area
		cursor="pointer"
		aria-label={label}
		aria-hidden="true"
		onclick={ontoggle}
	/>
	<div class="fold-bar-content flex items-center gap-2 {INSETS[inset]}">
		{@render lead?.()}
		<span class="pointer-events-auto flex">
			<Button
				icon
				size="xs"
				variant="ghost"
				aria-expanded={!collapsed}
				aria-label={label}
				onclick={ontoggle}
			>
				<FoldChevron open={!collapsed} />
			</Button>
		</span>
		{@render children()}
	</div>
</div>

<style>
.fold-bar {
	display: grid;
	grid-template-columns: minmax(0, 1fr);
	align-self: stretch;
}
.fold-bar > :global(*) {
	grid-area: 1 / 1;
	min-width: 0;
}
.fold-bar-content {
	pointer-events: none;
}
.range-bar {
	position: relative;
	display: block;
}
.range-bar > :global([data-fold-hit-area]) {
	position: absolute;
	inset: 0;
}
.range-bar .fold-bar-content {
	position: relative;
}
</style>
