<script lang="ts" module>
type BannerTone = "warning" | "info" | "neutral";
</script>

<script lang="ts">
import { setLucideProps } from "@lucide/svelte/context";
import type { Snippet } from "svelte";
import type { HTMLAttributes } from "svelte/elements";
import { CONTROL_GLYPH } from "./glyph-sizes.js";

interface Props
	extends Omit<HTMLAttributes<HTMLDivElement>, "class" | "style"> {
	tone: BannerTone;
	icon?: Snippet;
	children: Snippet;
}

const { tone, icon, children, ...rest }: Props = $props();

setLucideProps({ size: CONTROL_GLYPH });

const FRAME =
	"shrink-0 min-h-banded-lg py-1 px-3 flex items-center gap-2 shadow-hairline";

const TONES: Record<
	BannerTone,
	{ readonly fill: string; readonly icon: string }
> = {
	warning: {
		fill: "bg-banner-warning-bg",
		icon: "text-banner-warning-border",
	},
	info: { fill: "bg-banner-info-bg", icon: "text-banner-info-border" },
	neutral: { fill: "bg-muted-bg", icon: "text-text-muted" },
};
</script>

<div {...rest} class={[FRAME, TONES[tone].fill]}>
	{#if icon}
		<span class={["inline-flex items-center shrink-0", TONES[tone].icon]}
			>{@render icon()}</span
		>
	{/if}
	{@render children()}
</div>
