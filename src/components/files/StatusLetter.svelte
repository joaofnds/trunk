<script lang="ts">
import type { Change } from "../../lib/command-replies.js";
import { STATUS_BADGES } from "../../lib/files/status-badges.js";

interface Props {
	status: Change;
	busy?: boolean;
}

const { status, busy = false }: Props = $props();

const badge = $derived(STATUS_BADGES[status]);
</script>

<span
	data-testid="status-letter"
	class={[
		"shrink-0 inline-flex items-center justify-center size-4 rounded font-mono font-semibold text-caption leading-none",
		busy && "animate-dim-late",
	]}
	data-tooltip={badge.title}
	style:color={badge.color}
	style:background={`color-mix(in oklch, ${badge.color} 6%, transparent)`}
	>{badge.letter}</span
>
