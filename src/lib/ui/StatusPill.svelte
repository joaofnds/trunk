<script lang="ts" module>
export type StatusTone = "done" | "lane" | "neutral";
</script>

<script lang="ts">
import type { Snippet } from "svelte";

interface Props {
	/** `done` in the success color, for a thing settled; `lane` in the color
	 *  an ancestor hands it through `--lane`, for a thing part done on that
	 *  side; `neutral` outlined in the muted text, for a thing still open. */
	tone?: StatusTone;
	/** A glyph and the status, as a review thread's state pill draws them. */
	children: Snippet;
}

let { tone = "neutral", children }: Props = $props();

const FRAME =
	"inline-flex items-center gap-1 shrink-0 h-control-sm pl-1 pr-2 rounded-full border font-sans text-small whitespace-nowrap";

const TONES: Record<StatusTone, string> = {
	done: "border-success-border bg-success-bg text-success",
	lane: "status-lane",
	neutral: "border-border text-text-muted",
};
</script>

<!-- A short state in a framed pill: how far one side of a conflict is taken. -->
<span class={[FRAME, TONES[tone]]}>{@render children()}</span>

<style>
.status-lane {
	color: var(--lane);
	border-color: color-mix(in oklch, var(--lane) 30%, transparent);
	background: color-mix(in oklch, var(--lane) 9%, transparent);
}
</style>
