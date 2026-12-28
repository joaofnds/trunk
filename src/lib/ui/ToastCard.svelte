<script lang="ts" module>
export type ToastTone = "success" | "danger";
</script>

<script lang="ts">
import CircleAlert from "@lucide/svelte/icons/circle-alert";
import CircleCheck from "@lucide/svelte/icons/circle-check";
import X from "@lucide/svelte/icons/x";
import type { HTMLButtonAttributes } from "svelte/elements";
import { CONTROL_GLYPH } from "./glyph-sizes.js";

interface Props extends Omit<HTMLButtonAttributes, "class" | "style"> {
	tone?: ToastTone;
	from?: string | undefined;
}

const {
	tone = "success",
	from,
	type = "button",
	tabindex = 0,
	children,
	...rest
}: Props = $props();

const BASE =
	"group flex w-full max-h-dropdown-max gap-2 overflow-y-auto px-3 py-2 text-left rounded border bg-surface-raised text-body text-text shadow-lg cursor-pointer " +
	"focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent";

const FRAMES: Record<ToastTone, string> = {
	success: "border-border",
	danger: "border-danger-border",
};

const MARK = "flex h-lh shrink-0 items-center";
</script>

<button {type} {tabindex} class={[BASE, FRAMES[tone]]} {...rest}>
	<span class={MARK}>
		{#if tone === "danger"}
			<CircleAlert size={CONTROL_GLYPH} class="text-danger" />
		{:else}
			<CircleCheck size={CONTROL_GLYPH} class="text-success" />
		{/if}
	</span>
	<span class="flex min-w-0 flex-1 flex-col">
		{#if from}
			<span class="text-callout text-text-muted wrap-anywhere">{from}</span>
		{/if}
		<span class="whitespace-pre-line wrap-anywhere"
			>{@render children?.()}</span
		>
	</span>
	{#if tone === "danger"}
		<span class="{MARK} text-text-muted group-hover:text-text-strong">
			<X size={CONTROL_GLYPH} />
		</span>
	{/if}
</button>
