<script lang="ts">
import type { HTMLButtonAttributes } from "svelte/elements";

interface ButtonRadio
	extends Omit<HTMLButtonAttributes, "class" | "style" | "aria-pressed"> {
	/** `swatch` is the same control filled with the color an ancestor hands
	 *  it through `--lane`, for a choice among colors. */
	readonly variant?: "button" | "swatch";
	/** Whether this is the one of its set that is chosen. */
	readonly checked: boolean;
}

interface MarkRadio {
	/** The same mark drawn as decoration, for a legend that explains it. */
	readonly variant: "mark";
	readonly checked: boolean;
	readonly type?: never;
}

let {
	variant = "button",
	checked,
	type = "button",
	...rest
}: ButtonRadio | MarkRadio = $props();

const FRAME =
	"radio inline-flex shrink-0 items-center justify-center rounded-full p-0";

const SWATCH = "radio-swatch";

const BUTTON =
	"cursor-pointer " +
	"focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent";
</script>

<!--
	The round mark that says which one of a set is chosen: the active review,
	where new comments land. Pressing it chooses its own; it is a toggle button
	rather than a radio input, since choosing is the only thing it does and the
	set has no arrow-key travel of its own.
-->
{#if variant === "mark"}
	<span
		class={FRAME}
		data-checked={checked ? "" : undefined}
		aria-hidden="true"
	></span>
{:else}
	<button
		{type}
		class={[FRAME, variant === "swatch" ? SWATCH : null, BUTTON]}
		aria-pressed={checked}
		data-checked={checked ? "" : undefined}
		{...rest}
	></button>
{/if}

<style>
.radio {
	width: calc(7 * var(--u) / 2);
	height: calc(7 * var(--u) / 2);
	border: 1px solid var(--color-text-subtle);
	background: transparent;
}
.radio[data-checked] {
	border-color: var(--color-accent);
}
button.radio:not([data-checked]):hover {
	border-color: var(--color-text);
}
/* A swatch is its color, so the ring that marks the chosen one stands off it
   by a gap of the surface it sits on. */
.radio-swatch {
	width: calc(5 * var(--u));
	height: calc(5 * var(--u));
	border: 0;
	background: var(--lane);
}
.radio-swatch[data-checked] {
	box-shadow:
		0 0 0 2px var(--color-surface-raised),
		0 0 0 3px var(--color-text-strong);
}
.radio-swatch:not([data-checked]):hover {
	box-shadow:
		0 0 0 2px var(--color-surface-raised),
		0 0 0 3px var(--color-text-subtle);
}
.radio:not(.radio-swatch)[data-checked]::after {
	content: "";
	width: calc(3 * var(--u) / 2);
	height: calc(3 * var(--u) / 2);
	border-radius: 50%;
	background: var(--color-accent);
}
</style>
