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

const FRAME = "inline-flex items-center";
const CURSORS = {
	free: "cursor-pointer",
	held: "cursor-default",
	busy: "cursor-progress",
};
const TRACK =
	"track relative inline-flex shrink-0 items-center rounded-full transition-colors motion-reduce:transition-none peer-focus-visible:outline-2 peer-focus-visible:outline-offset-1 peer-focus-visible:outline-accent";
const TRACKS = {
	on: "bg-accent-deep",
	off: "bg-border-strong ring-1 ring-inset ring-border-control",
	held: "bg-muted-bg ring-1 ring-inset ring-border",
};
const THUMB = "thumb absolute rounded-full";
const THUMBS = {
	lit: "bg-text-strong shadow-sm",
	held: "bg-text-disabled",
};

type Stance = keyof typeof CURSORS;

/** How the switch stands toward a press: a change under way shows where the
 *  setting is going, and a setting the state does not offer to change, grey. */
function stanceOf(held: boolean, underway: boolean): Stance {
	if (underway) return "busy";
	if (held) return "held";

	return "free";
}

function trackOf(stance: Stance, on: boolean): string {
	if (stance === "held") return TRACKS.held;

	return on ? TRACKS.on : TRACKS.off;
}

const stance = $derived(stanceOf(disabled, busy));
const track = $derived(trackOf(stance, checked));
const thumb = $derived(stance === "held" ? THUMBS.held : THUMBS.lit);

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
		class="peer sr-only"
		aria-label={label}
		aria-busy={busy}
		aria-checked={checked}
		{checked}
		disabled={disabled || busy}
		onchange={asked}
	>
	<span class={[TRACK, track]}>
		<span class={[THUMB, thumb, checked && "on"]}></span>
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
