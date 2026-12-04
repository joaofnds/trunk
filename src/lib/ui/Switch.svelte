<script lang="ts">
interface Props {
	/** Whether the setting is on, as its caller holds it. */
	checked: boolean;
	/** Names the setting for assistive tech. */
	label: string;
	/** Holds it where the state does not offer the change. */
	disabled?: boolean;
	/** Holds it while its change is under way, and says so. */
	busy?: boolean;
	/** Asks for the setting to be turned on or off. */
	onchange?(on: boolean): void;
}

let {
	checked,
	label,
	disabled = false,
	busy = false,
	onchange,
}: Props = $props();

const FRAME =
	"inline-flex items-center cursor-pointer has-disabled:cursor-default";
const TRACK =
	"track relative inline-flex shrink-0 items-center rounded-full transition-colors motion-reduce:transition-none peer-focus-visible:outline-2 peer-focus-visible:outline-offset-1 peer-focus-visible:outline-accent";
const TRACKS = { on: "bg-accent", off: "bg-border-strong" };
const HELD = "opacity-50";
const THUMB = "thumb absolute rounded-full bg-text-strong shadow-sm";

/** Ask for the change, and show what the caller holds until it changes it, so a
 *  change the caller asks about first or refuses never shows as made. */
function asked(event: Event & { currentTarget: HTMLInputElement }) {
	const on = event.currentTarget.checked;
	event.currentTarget.checked = checked;
	onchange?.(on);
}
</script>

<!--
	A setting that takes effect at once. A checkbox with the switch role, so
	assistive tech reads it as a switch and Space toggles it, drawn as a track
	and a thumb.
-->
<label class={FRAME}>
	<input
		type="checkbox"
		role="switch"
		class="peer sr-only"
		aria-label={label}
		aria-busy={busy}
		aria-checked={checked}
		{checked}
		disabled={disabled || busy}
		onchange={asked}
	>
	<span
		class={[
			TRACK,
			checked ? TRACKS.on : TRACKS.off,
			(disabled || busy) && HELD,
		]}
	>
		<span class={[THUMB, checked && "on"]}></span>
	</span>
</label>

<style>
.track {
	width: calc(8 * var(--u));
	height: var(--control-sm-h);
}

.thumb {
	top: calc(var(--u) / 2);
	left: calc(var(--u) / 2);
	width: var(--control-xs-h);
	height: var(--control-xs-h);
	transition: transform var(--duration-fast) var(--ease-standard);
}

.thumb.on {
	transform: translateX(calc(3 * var(--u)));
}

@media (prefers-reduced-motion: reduce) {
	.thumb {
		transition: none;
	}
}
</style>
