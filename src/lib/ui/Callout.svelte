<script lang="ts" module>
export type CalloutTone = "neutral" | "warning" | "danger";
</script>

<script lang="ts">
import CircleAlert from "@lucide/svelte/icons/circle-alert";
import Info from "@lucide/svelte/icons/info";
import TriangleAlert from "@lucide/svelte/icons/triangle-alert";
import type { Snippet } from "svelte";

interface Props {
	/** `neutral` for information, `warning` for a state the user clears, both
	 *  notes read in place, `danger` for a step that failed, which is announced. */
	tone?: CalloutTone;
	children: Snippet;
	/** The buttons that act on the note, laid under its text. */
	action?: Snippet;
}

let { tone = "neutral", children, action }: Props = $props();

const FRAME = "flex gap-2 rounded border px-3 py-2";
const FRAMES: Record<CalloutTone, string> = {
	neutral: "border-border bg-muted-bg",
	warning: "border-warning-border bg-banner-warning-bg",
	danger: "border-danger-border bg-danger-bg",
};
const GLYPH = "flex shrink-0 items-center h-control-xs";
const GLYPHS: Record<CalloutTone, string> = {
	neutral: "text-text-muted",
	warning: "text-warning",
	danger: "text-danger",
};
const TEXT =
	"flex min-w-0 flex-1 flex-col gap-2 text-callout text-text wrap-anywhere";
const ACTIONS = "flex flex-wrap gap-2";
</script>

<!-- A framed note inside a surface: a glyph, its text, and the actions under it. -->
<div role={tone === "danger" ? "alert" : "note"} class={[FRAME, FRAMES[tone]]}>
	<span class={[GLYPH, GLYPHS[tone]]}>
		{#if tone === "neutral"}
			<Info size={14} />
		{:else if tone === "warning"}
			<TriangleAlert size={14} />
		{:else}
			<CircleAlert size={14} />
		{/if}
	</span>
	<div class={TEXT}>
		<div>{@render children()}</div>
		{#if action}
			<div class={ACTIONS}>{@render action()}</div>
		{/if}
	</div>
</div>
