<script lang="ts">
import type { Snippet } from "svelte";

interface Props {
	/** What the folded content is about, which a press unfolds. */
	label: string;
	children: Snippet;
}

let { label, children }: Props = $props();

const FRAME = "px-1 text-callout text-text-muted";
const SUMMARY =
	"w-fit cursor-pointer select-none rounded hover:text-text focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-accent";
</script>

<!-- Content kept folded under its label until the user asks for it, with the
     platform's disclosure triangle. -->
<details class={FRAME}>
	<summary class={SUMMARY}>{label}</summary>
	<div class="mt-2">{@render children()}</div>
</details>
