<script lang="ts" module>
import type { Component } from "svelte";

interface ListedSection {
	readonly id: string;
	readonly name: string;
	readonly icon: Component<{ readonly size?: number; readonly class?: string }>;
}
</script>

<script lang="ts" generics="Section extends ListedSection">
import Row from "./Row.svelte";

interface Props {
	label: string;
	sections: readonly Section[];
	selected: Section;
	onselect(section: Section): void;
}

const { label, sections, selected, onselect }: Props = $props();

let list: HTMLDivElement | undefined = $state();

const LIST = "keyed-list flex flex-col gap-1 focus-visible:outline-hidden";
const ENTRY = "flex min-w-0 items-center gap-2";

function stepped(event: KeyboardEvent) {
	const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
	if (step === undefined) return;

	event.preventDefault();
	const at = sections.findIndex((section) => section.id === selected.id);
	const next = sections[at + step];
	if (next) onselect(next);
}
</script>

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
			onfocus={() => list?.focus({ preventScroll: true })}
			onclick={() => onselect(section)}
			><span class={ENTRY}
				><Icon size={14} class="shrink-0" />
				<span class="truncate">{section.name}</span></span
			></Row
		>
	{/each}
</div>
