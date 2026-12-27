<script lang="ts" module>
export function optionId(list: string, item: number): string {
	return `${list}-option-${item}`;
}
</script>

<script lang="ts">
import type { RecentPicker } from "../../lib/picker/recent-picker.svelte.js";
import { isChoice } from "../../lib/picker/recent-picker-items.js";
import PickerOption from "./PickerOption.svelte";

interface Props {
	id: string;
	picker: RecentPicker;
}

const { id, picker }: Props = $props();

let listbox: HTMLDivElement;

export function revealHighlighted() {
	listbox
		.querySelectorAll('[role="option"]')
		[picker.search.marked]?.scrollIntoView({ block: "nearest" });
}

export function showFromTop() {
	listbox.scrollTop = 0;
}
</script>

<div
	bind:this={listbox}
	{id}
	role="listbox"
	aria-label={picker.labels.list}
	class="flex flex-col py-1 max-h-dropdown-max overflow-y-auto"
>
	{#each picker.items as item, i (i)}
		{#if isChoice(item)}
			<PickerOption
				id={optionId(id, i)}
				choice={item}
				machines={picker.machines}
				selected={item === picker.choices[picker.search.marked]}
				onhighlight={() => picker.highlight(item)}
				onchoose={() => picker.choose(item)}
			/>
		{:else if item.kind === "section"}
			<div class="px-3 pt-3 pb-1 text-caption text-text-subtle">
				{item.label}
			</div>
		{:else}
			<p class="px-3 py-2 text-callout text-text-subtle">{item.text}</p>
		{/if}
	{/each}
</div>
