<script lang="ts" module>
/** A tone drawn as a flat dot of its own hue. */
export type StatusDotPaint = "on" | "off" | "attention" | "fault";
export type StatusDotTone = StatusDotPaint | "busy";
</script>

<script lang="ts">
import LoaderCircle from "@lucide/svelte/icons/loader-circle";

interface Props {
	/** `on` for a state that works, `off` for one at rest, `attention` for one
	 *  that is not right yet, `fault` for one that stays wrong until the user
	 *  changes something, `busy` for a step under way, which turns the spinner. */
	tone: StatusDotTone;
}

let { tone }: Props = $props();

const DOT = "inline-block size-2 shrink-0 rounded-full";
const TONES: Record<StatusDotPaint, string> = {
	on: "bg-success",
	off: "bg-text-subtle",
	attention: "bg-warning",
	fault: "bg-danger",
};
const SPINNER = "inline-flex shrink-0 text-accent";
const TURNING = "animate-spin motion-reduce:animate-none";
</script>

<!-- Decoration: the words beside it carry the state. -->
{#if tone === "busy"}
	<span aria-hidden="true" class={SPINNER}
		><LoaderCircle size={12} class={TURNING} /></span
	>
{:else}
	<span aria-hidden="true" class={[DOT, TONES[tone]]}></span>
{/if}
