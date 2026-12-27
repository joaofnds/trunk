<script lang="ts">
interface Props {
	checked: boolean;
	label: string;
	disabled?: boolean;
	busy?: boolean;
	onchange?(on: boolean): void;
}

const {
	checked,
	label,
	disabled = false,
	busy = false,
	onchange,
}: Props = $props();

const FRAME = "inline-flex items-center";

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

function stanceOf(asked: { disabled: boolean; busy: boolean }): Stance {
	if (asked.disabled) return "disabled";

	if (asked.busy) return "busy";

	return "free";
}

function trackOf(press: Stance, on: boolean): keyof typeof TRACKS {
	if (press === "disabled") return "disabled";

	return on ? "on" : "off";
}

const stance = $derived(stanceOf({ disabled, busy }));
const track = $derived(trackOf(stance, checked));

/** Ask for the change, and show what the caller holds until it changes it, so a
 *  change the caller asks about first or refuses never shows as made. */
function ask(event: Event & { currentTarget: HTMLInputElement }) {
	const on = event.currentTarget.checked;
	event.currentTarget.checked = checked;
	if (stance === "free") onchange?.(on);
}
</script>

<label class={[FRAME, CURSORS[stance]]}>
	<input
		type="checkbox"
		role="switch"
		tabindex={0}
		class="peer sr-only outline-hidden"
		aria-label={label}
		aria-busy={busy}
		aria-checked={checked}
		aria-disabled={stance !== "free" || undefined}
		{checked}
		onchange={ask}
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
