<script lang="ts" module>
type StatusTone = "done" | "lane" | "neutral";
</script>

<script lang="ts">
import { setLucideProps } from "@lucide/svelte/context";
import type { Snippet } from "svelte";
import { TEXT_GLYPH } from "./glyph-sizes.js";

interface Props {
	tone?: StatusTone;
	children: Snippet;
}

const { tone = "neutral", children }: Props = $props();

setLucideProps({ size: TEXT_GLYPH });

const FRAME =
	"inline-flex items-center gap-1 shrink-0 h-control-sm pl-1 pr-2 rounded-full border font-sans text-small whitespace-nowrap";

const TONES: Record<StatusTone, string> = {
	done: "border-success-border bg-success-bg text-success",
	lane: "status-lane",
	neutral: "border-border text-text-muted",
};
</script>

<span class={[FRAME, TONES[tone]]}>{@render children()}</span>

<style>
.status-lane {
	color: var(--lane);
	border-color: color-mix(in oklch, var(--lane) 30%, transparent);
	background: color-mix(in oklch, var(--lane) 9%, transparent);
}
</style>
