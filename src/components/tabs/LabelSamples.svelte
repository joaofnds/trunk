<script lang="ts">
import { pageText } from "../../lib/page-text.svelte.js";
import type { TabLabel } from "../../lib/tabs/strip-labels.js";

interface Props {
	labels: ReadonlyMap<string, TabLabel>;
	labelWidth: number;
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
	pageText();
	labelWidth = whole.offsetWidth;
	prefixWidth = prefixes.offsetWidth;
});

const PREFIX_LETTERS = 5;

function prefixOf({ letters }: TabLabel): string {
	return `${letters.slice(0, PREFIX_LETTERS).join("")}…`;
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
	class="samples w-max h-0 grid invisible text-callout font-medium whitespace-nowrap"
	bind:this={prefixes}
>
	{#each labels as [id, label] (id)}
		{@render sample(prefixOf(label))}
	{/each}
</span>
<span
	class="samples w-max h-0 grid invisible text-callout font-medium whitespace-nowrap"
	bind:this={whole}
>
	{#each labels as [id, label] (id)}
		{@render sample(textOf(label))}
	{/each}
</span>

<style>
.samples > span::before {
	content: attr(data-sample);
}
</style>
