<script lang="ts">
import { exactDate } from "../lib/exact-date.js";
import { getMinuteClock } from "../lib/minute-clock.svelte.js";
import { compactLabel, relativeLabel } from "../lib/relative-time.js";

interface Props {
	/** Seconds since the epoch, as git stores it. */
	at: number;
	/** Leaves out the "ago". */
	compact?: boolean;
}

const { at, compact = false }: Props = $props();

const clock = getMinuteClock();

const label = $derived(
	(compact ? compactLabel : relativeLabel)(at, { nowMinute: clock.minute }),
);
</script>

<time
	class="shrink-0 whitespace-nowrap text-small tabular-nums text-text-subtle"
	{...exactDate(at)}
	>{label}</time
>
