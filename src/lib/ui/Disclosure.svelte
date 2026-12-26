<script lang="ts">
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import type { Snippet } from "svelte";

interface Props {
	label: string;
	children: Snippet;
}

const { label, children }: Props = $props();

const FRAME = "px-1 text-callout text-text-muted";
const SUMMARY =
	"summary flex w-fit list-none cursor-pointer select-none items-center gap-1 rounded hover:text-text focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent";
const COLUMN = "inline-flex w-3 shrink-0";
const CHEVRON = "chevron transition-transform motion-reduce:transition-none";
const BODY = "mt-2 flex gap-1";
</script>

<details class={FRAME}>
	<summary class={SUMMARY}
		><span aria-hidden="true" class={[COLUMN, CHEVRON]}
			><ChevronRight size={12} /></span
		><span>{label}</span></summary
	>
	<div class={BODY}>
		<span aria-hidden="true" class={COLUMN}></span>
		<div class="min-w-0 flex-1">{@render children()}</div>
	</div>
</details>

<style>
/* WebKit draws its own triangle until this marker is hidden. */
.summary::-webkit-details-marker {
	display: none;
}

/* A child combinator, where a `group-open:` variant would match any open
   ancestor and turn the chevron of a fold nested in an open one. */
details[open] > .summary > .chevron {
	transform: rotate(90deg);
}
</style>
