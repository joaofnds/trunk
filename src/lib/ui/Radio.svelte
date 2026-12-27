<script lang="ts">
import type { HTMLButtonAttributes } from "svelte/elements";

interface ButtonRadio
	extends Omit<
		HTMLButtonAttributes,
		"class" | "style" | "aria-pressed" | "title"
	> {
	readonly tooltip?: string;
	readonly variant?: "button";
	readonly checked: boolean;
}

interface MarkRadio {
	readonly variant: "mark";
	readonly tooltip?: never;
	readonly checked: boolean;
	readonly type?: never;
	readonly tabindex?: never;
}

const {
	variant = "button",
	checked,
	tooltip,
	type = "button",
	tabindex = 0,
	...rest
}: ButtonRadio | MarkRadio = $props();

const FRAME =
	"radio inline-flex shrink-0 items-center justify-center rounded-full";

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
		{tabindex}
		class={[FRAME, BUTTON]}
		aria-pressed={checked}
		data-checked={checked ? "" : undefined}
		data-tooltip={tooltip}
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
.radio[data-checked]::after {
	content: "";
	width: calc(3 * var(--u) / 2);
	height: calc(3 * var(--u) / 2);
	border-radius: 50%;
	background: var(--color-accent);
}
</style>
