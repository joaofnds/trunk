<script lang="ts">
// The picker's list: its headings, what it says of the Macs, and the choices the
// highlight moves through.
import type { RecentPicker } from "../../lib/picker/recent-picker.svelte.js";
import { isChoice } from "../../lib/picker/recent-picker-items.js";
import PickerOption from "./PickerOption.svelte";

let { picker }: { picker: RecentPicker } = $props();

let listbox: HTMLDivElement;

export function revealHighlighted() {
	listbox
		.querySelectorAll('[role="option"]')
		[picker.highlighted]?.scrollIntoView({ block: "nearest" });
}
</script>

<div
	bind:this={listbox}
	role="listbox"
	aria-label={picker.labels.list}
	class="flex flex-col py-1 max-h-dropdown-max overflow-y-auto"
>
	{#each picker.items as item, i (i)}
		{#if isChoice(item)}
			<PickerOption
				choice={item}
				machines={picker.machines}
				selected={item === picker.choices[picker.highlighted]}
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
