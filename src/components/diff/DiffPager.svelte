<script lang="ts">
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import ChevronUp from "@lucide/svelte/icons/chevron-up";
import type { DiffNav, StopPosition } from "../../lib/diff/diff-nav.js";
import type { ContentMode } from "../../lib/files/diff-modes.js";
import Button from "../../lib/ui/Button.svelte";

interface Props {
	/** Where the reader is among the diff's stops. */
	position: StopPosition;
	contentMode: ContentMode;
	onstep: DiffNav["step"];
}

let { position, contentMode, onstep }: Props = $props();

const stop = $derived(contentMode === "hunk" ? "hunk" : "change");
</script>

<fieldset
	class="inline-flex shrink-0 items-center"
	aria-label="Diff navigation"
>
	<Button
		icon
		size="sm"
		variant="ghost"
		aria-label="Previous {stop}"
		aria-keyshortcuts="["
		tooltip="Previous {stop}  ["
		aria-disabled={position.previous < 0}
		onclick={() => onstep(-1)}
	>
		<ChevronUp size={14} aria-hidden="true" />
	</Button>
	<span
		role="status"
		aria-label={contentMode === "hunk" ? "Hunk" : "Change"}
		class="position text-caption text-text-muted tabular-nums"
		><span>{position.current}</span> / <span>{position.total}</span></span
	>
	<Button
		icon
		size="sm"
		variant="ghost"
		aria-label="Next {stop}"
		aria-keyshortcuts="]"
		tooltip="Next {stop}  ]"
		aria-disabled={position.next < 0}
		onclick={() => onstep(1)}
	>
		<ChevronDown size={14} aria-hidden="true" />
	</Button>
</fieldset>

<style>
.position {
	display: grid;
	grid-template-columns: 1fr auto 1fr;
	column-gap: var(--space-1);
	text-align: end;
}
</style>
