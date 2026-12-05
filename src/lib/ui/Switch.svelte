<script lang="ts">
interface Props {
	/** Whether the setting is on, as its caller holds it. */
	checked: boolean;
	/** Names the setting for assistive tech. */
	label: string;
	/** Greys it out where the state does not offer the change, even while a
	 *  step is under way. */
	disabled?: boolean;
	/** Holds it while its change is under way, still drawn where `checked`
	 *  stands, and says so. */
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

const FRAME = "inline-flex items-center";

/** How the switch takes a press: freely, not at all where the state does not
 *  offer the change, or not while its change is under way. */
type Stance = "free" | "disabled" | "busy";

const CURSORS: Record<Stance, string> = {
	free: "cursor-pointer",
	disabled: "cursor-default",
	busy: "cursor-progress",
};
const TRACK =
	"track relative inline-flex shrink-0 items-center rounded-full transition-colors motion-reduce:transition-none peer-focus-visible:outline-2 peer-focus-visible:outline-offset-1 peer-focus-visible:outline-accent";
const TRACKS = {
	on: "bg-accent-deep",
	off: "bg-border-strong ring-1 ring-inset ring-border-control",
	disabled: "bg-muted-bg ring-1 ring-inset ring-border",
};
const THUMB = "thumb absolute rounded-full";
const THUMBS = {
	lit: "bg-text-strong shadow-sm",
	disabled: "bg-text-disabled",
};

/** A switch the state does not offer to change stays grey whatever is under
 *  way, so a step that leaves it so never lights it on the way. */
function stanceOf(asked: { disabled: boolean; busy: boolean }): Stance {
	if (asked.disabled) return "disabled";
	if (asked.busy) return "busy";

	return "free";
}

/** Which track it draws: grey where disabled, else where `checked` stands. */
function trackOf(stance: Stance, on: boolean): keyof typeof TRACKS {
	if (stance === "disabled") return "disabled";

	return on ? "on" : "off";
}

const stance = $derived(stanceOf({ disabled, busy }));
const track = $derived(trackOf(stance, checked));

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
<label class={[FRAME, CURSORS[stance]]}>
	<input
		type="checkbox"
		role="switch"
		class="peer sr-only outline-hidden"
		aria-label={label}
		aria-busy={busy}
		aria-checked={checked}
		{checked}
		disabled={disabled || busy}
		onchange={asked}
	>
	<span class={[TRACK, TRACKS[track]]}>
		<span
			class={[
				THUMB,
				THUMBS[stance === "disabled" ? "disabled" : "lit"],
				checked && "on",
			]}
		></span>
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
