<script lang="ts">
interface Props {
	/** How far the work has come, from 0 to 100. Work with no measure of how
	 *  far it has come turns the app's spinner instead. */
	value: number;
	/** What is under way, for assistive tech. */
	label: string;
	/** `bar` (the default) runs across the width it is given, and `ring` stands
	 *  in a control's glyph. */
	shape?: "bar" | "ring";
}

let { value, label, shape = "bar" }: Props = $props();

const BAR =
	"progress block h-1 w-full appearance-none overflow-clip rounded-full border-0 bg-muted-bg ring-1 ring-inset ring-border";
const RING = "inline-flex shrink-0";
const RING_TRACK = "stroke-border";
const RING_ARC = "stroke-accent";
</script>

{#if shape === "ring"}
	<span
		role="progressbar"
		aria-label={label}
		aria-valuemin={0}
		aria-valuemax={100}
		aria-valuenow={value}
		class={RING}
	>
		<svg width="14" height="14" viewBox="0 0 24 24" aria-hidden="true">
			<circle
				class={RING_TRACK}
				cx="12"
				cy="12"
				r="9"
				fill="none"
				stroke-width="2"
			/>
			<!-- A round end on an empty arc would draw a dot, a start the work has not made. -->
			{#if value > 0}
				<circle
					class={RING_ARC}
					cx="12"
					cy="12"
					r="9"
					fill="none"
					stroke-width="2"
					stroke-linecap="round"
					pathLength="100"
					stroke-dasharray={`${value} 100`}
					transform="rotate(-90 12 12)"
				/>
			{/if}
		</svg>
	</span>
{:else}
	<progress aria-label={label} max={100} {value} class={BAR}></progress>
{/if}

<style>
/* Left unstyled, WebKit paints its own grey groove over the track. */
.progress::-webkit-progress-bar {
	background: transparent;
}

.progress::-webkit-progress-value {
	background: var(--color-accent);
	border-radius: var(--radius-pill);
}
</style>
