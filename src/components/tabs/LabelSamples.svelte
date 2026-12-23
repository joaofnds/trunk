<script lang="ts">
import { pageFonts } from "../../lib/settings/page-fonts.svelte.js";
import type { TabLabel } from "../../lib/tabs/strip-labels.js";

interface Props {
	labels: ReadonlyMap<string, TabLabel>;
	/** The width of the widest label, everything it shows included. */
	labelWidth: number;
	/** The width of the widest label's first letters. */
	prefixWidth: number;
}

let {
	labels,
	labelWidth = $bindable(),
	prefixWidth = $bindable(),
}: Props = $props();

let whole: HTMLSpanElement;
let prefixes: HTMLSpanElement;

$effect(() => {
	void labels;
	pageFonts();
	labelWidth = whole.offsetWidth;
	prefixWidth = prefixes.offsetWidth;
});

function prefixOf({ letters }: TabLabel): string {
	return `${letters.slice(0, 5).join("")}…`;
}

function textOf({ name, machine, parent }: TabLabel): string {
	return [name, machine, parent && parent.ancestor + parent.tail]
		.filter(Boolean)
		.join(" ");
}
</script>

<!-- Draws every label unseen and stacked in one cell, so the browser says how
	wide the widest is in the font the page has. -->
{#snippet sample(text: string)}
	<span class="col-start-1 row-start-1" data-sample={text}></span>
{/snippet}

<span
	class="samples grid invisible text-callout font-medium whitespace-nowrap"
	bind:this={prefixes}
>
	{#each labels as [id, label] (id)}
		{@render sample(prefixOf(label))}
	{/each}
</span>
<span
	class="samples grid invisible text-callout font-medium whitespace-nowrap"
	bind:this={whole}
>
	{#each labels as [id, label] (id)}
		{@render sample(textOf(label))}
	{/each}
</span>

<style>
.samples {
	width: max-content;
	height: 0;
}

.samples > span::before {
	content: attr(data-sample);
}
</style>
