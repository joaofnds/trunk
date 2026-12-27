<script lang="ts" module>
type StatusDotPaint = "on" | "off" | "attention" | "fault";
export type StatusDotTone = StatusDotPaint | "busy";
</script>

<script lang="ts">
import LoaderCircle from "@lucide/svelte/icons/loader-circle";

interface Props {
	tone: StatusDotTone;
}

const { tone }: Props = $props();

/** An 8px dot in a clear border that brings it to the spinner's 12px, so the
 *  words after it hold still as the tone changes. */
const DOT =
	"inline-block size-3 shrink-0 rounded-full border-2 border-transparent bg-clip-padding";
const TONES: Record<StatusDotPaint, string> = {
	on: "bg-success",
	off: "bg-text-subtle",
	attention: "bg-warning",
	fault: "bg-danger",
};
const SPINNER = "inline-flex shrink-0 text-accent";
const TURNING = "animate-spin motion-reduce:animate-none";
</script>

{#if tone === "busy"}
	<span aria-hidden="true" class={SPINNER}
		><LoaderCircle size={12} class={TURNING} /></span
	>
{:else}
	<span aria-hidden="true" class={[DOT, TONES[tone]]}></span>
{/if}
