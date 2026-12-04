<script lang="ts" module>
import type { Component } from "svelte";

export interface ListedSection {
	readonly id: string;
	readonly name: string;
	readonly icon: Component<{ size?: number; class?: string }>;
}
</script>

<script lang="ts" generics="Section extends ListedSection">
import Row from "./Row.svelte";

interface Props {
	/** Names the list for assistive tech. */
	label: string;
	sections: readonly Section[];
	/** The section on show. */
	selected: Section;
	/** Asks for `section` to be shown. */
	onselect(section: Section): void;
}

let { label, sections, selected, onselect }: Props = $props();

let list: HTMLDivElement | undefined = $state();

const LIST = "sections flex flex-col gap-1 focus-visible:outline-hidden";
const ENTRY = "flex min-w-0 items-center gap-2";

/** Ask for the section the arrow key moves to, staying put at either end. */
function stepped(event: KeyboardEvent) {
	const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
	if (step === undefined) return;

	event.preventDefault();
	const at = sections.findIndex((section) => section.id === selected.id);
	const next = sections[at + step];
	if (next) onselect(next);
}
</script>

<!--
	The sections of a window as a source list, as macOS System Settings lists
	its panes. The list holds the focus and the arrow keys; a press on a row
	shows its section. While the keyboard has the list, an inset accent marks
	the section on show, as it marks the cursor in the app's other lists.
-->
<div
	bind:this={list}
	role="listbox"
	tabindex="0"
	aria-label={label}
	class={LIST}
	onkeydown={stepped}
>
	{#each sections as section (section.id)}
		{@const Icon = section.icon}
		<Row
			role="option"
			tabindex={-1}
			selected={section.id === selected.id}
			onfocus={() => list?.focus()}
			onclick={() => onselect(section)}
			><span class={ENTRY}
				><Icon size={14} class="shrink-0" />
				<span class="truncate">{section.name}</span></span
			></Row
		>
	{/each}
</div>

<style>
.sections:focus-visible :global([aria-selected="true"]) {
	box-shadow: inset 2px 0 var(--color-accent);
}
</style>
