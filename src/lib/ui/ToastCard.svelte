<script lang="ts" module>
export type ToastTone = "neutral" | "danger";
</script>

<script lang="ts">
import type { HTMLButtonAttributes } from "svelte/elements";

interface Props extends Omit<HTMLButtonAttributes, "class" | "style"> {
	tone?: ToastTone;
}

const {
	tone = "neutral",
	type = "button",
	tabindex = 0,
	children,
	...rest
}: Props = $props();

const BASE =
	"block w-full max-h-dropdown-max overflow-y-auto text-left whitespace-pre-line wrap-anywhere px-4 py-2 rounded border text-body font-medium shadow-lg cursor-pointer " +
	"focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent";

const TONES: Record<ToastTone, string> = {
	neutral: "bg-surface-raised border-border text-text",
	danger: "bg-toast-error-bg border-danger-border text-danger",
};
</script>

<button {type} {tabindex} class={[BASE, TONES[tone]]} {...rest}>
	{@render children?.()}
</button>
