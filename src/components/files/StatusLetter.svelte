<script lang="ts">
import type { Change } from "../../lib/command-replies.js";
import { STATUS_BADGES } from "../../lib/files/status-badges.js";

interface Props {
	status: Change;
	muted?: boolean;
}

const { status, muted = false }: Props = $props();

const badge = $derived(STATUS_BADGES[status]);
</script>

<!-- The letter git marks a changed file with, on a tint of its own color. Muted,
     it waits for the file it marks to load. -->
<span
	data-testid="status-letter"
	class={[
		"shrink-0 inline-flex items-center justify-center size-4 rounded font-mono font-semibold text-caption leading-none",
		muted && "text-text-muted",
	]}
	data-tooltip={badge.title}
	style:color={muted ? undefined : badge.color}
	style:background={muted
		? undefined
		: `color-mix(in oklch, ${badge.color} 6%, transparent)`}
	>{badge.letter}</span
>
