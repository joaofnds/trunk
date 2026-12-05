<script lang="ts">
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import type { Snippet } from "svelte";

interface Props {
	/** What the folded content is about, which a press unfolds. */
	label: string;
	children: Snippet;
}

let { label, children }: Props = $props();

const FRAME = "group px-1 text-callout text-text-muted";
const SUMMARY =
	"summary flex w-fit list-none cursor-pointer select-none items-center gap-1 rounded hover:text-text focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent";
const CHEVRON =
	"inline-flex shrink-0 transition-transform group-open:rotate-90 motion-reduce:transition-none";
const BODY = "mt-2 pl-4";
</script>

<!-- Content kept folded under its label until the user asks for it, led by the
     chevron the app's folding lists use, which turns down as it unfolds. The
     content stands in by the chevron and its gap, in line with the label. -->
<details class={FRAME}>
	<summary class={SUMMARY}
		><span aria-hidden="true" class={CHEVRON}><ChevronRight size={12} /></span
		><span>{label}</span></summary
	>
	<div class={BODY}>{@render children()}</div>
</details>

<style>
/* WebKit draws its own triangle until this marker is hidden. */
.summary::-webkit-details-marker {
	display: none;
}
</style>
