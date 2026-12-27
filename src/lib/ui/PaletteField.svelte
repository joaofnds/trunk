<script lang="ts">
import type { Snippet } from "svelte";
import type { HTMLInputAttributes } from "svelte/elements";
import { inputMethodTakes } from "../keyboard.js";
import type { ListSearch } from "../list-search.svelte.js";

type Pressed = KeyboardEvent & { readonly currentTarget: HTMLInputElement };

interface Props {
	readonly "aria-label": string;
	readonly search: ListSearch;
	readonly list: {
		readonly id: string;
		readonly open: boolean;
		readonly active: string | undefined;
	};
	readonly onkeydown: (event: Pressed) => void;
	readonly placeholder?: HTMLInputAttributes["placeholder"];
	readonly "aria-describedby"?: string | undefined;
	readonly ref?: HTMLInputElement | null | undefined;
	readonly leading?: Snippet | undefined;
	readonly trailing?: Snippet | undefined;
}

let {
	search,
	list,
	onkeydown,
	ref = $bindable(),
	leading,
	trailing,
	...rest
}: Props = $props();

function pressed(event: Pressed) {
	if (!inputMethodTakes(event)) onkeydown(event);
}
</script>

<div class="flex shrink-0 items-center gap-1 border-b border-border">
	{#if leading}
		<div class="shrink-0 pl-2">{@render leading()}</div>
	{/if}
	<input
		type="text"
		role="combobox"
		class="min-w-0 flex-1 px-3 py-2 bg-surface-raised text-body text-text focus:outline-hidden"
		aria-autocomplete="list"
		aria-expanded={list.open}
		aria-controls={list.open ? list.id : undefined}
		aria-activedescendant={list.active}
		bind:value={search.text}
		bind:this={ref}
		onkeydown={pressed}
		{...rest}
	>
	{#if trailing}
		<div class="shrink-0 pr-2">{@render trailing()}</div>
	{/if}
</div>
