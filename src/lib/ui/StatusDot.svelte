<script lang="ts" module>
export type StatusDotTone = "on" | "off" | "attention" | "busy";
</script>

<script lang="ts">
interface Props {
	/** `on` for a state that works, `off` for one at rest, `attention` for one
	 *  the user clears, `busy` for a step under way, which pulses. */
	tone: StatusDotTone;
}

let { tone }: Props = $props();

const DOT = "inline-block size-2 shrink-0 rounded-full";
const TONES: Record<StatusDotTone, string> = {
	on: "bg-success ring-4 ring-success-bg",
	off: "bg-text-subtle",
	attention: "bg-warning ring-4 ring-warning-bg",
	busy: "bg-accent animate-pulse motion-reduce:animate-none",
};
</script>

<!-- Decoration: the words beside it carry the state. -->
<span aria-hidden="true" class={[DOT, TONES[tone]]}></span>
