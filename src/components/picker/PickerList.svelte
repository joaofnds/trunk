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

<div class="grid min-h-0 grid-cols-1 grid-rows-1">
	<div
		bind:this={listbox}
		{id}
		role="listbox"
		aria-label={picker.labels.list}
		aria-busy={picker.listing}
		class="col-start-1 row-start-1 flex flex-col py-1 max-h-dropdown-max overflow-y-auto"
	>
		{#each picker.items as item, index (index)}
			{#if isChoice(item)}
				<PickerOption
					id={optionId(id, index)}
					choice={item}
					machines={picker.machines}
					selected={item === picker.highlighted}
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
	{#if picker.listing}
		<p
			class="animate-appear-late isolate col-start-1 row-start-1 bg-surface-raised p-3 text-callout text-text-subtle"
		>
			Listing folders…
		</p>
	{/if}
</div>
