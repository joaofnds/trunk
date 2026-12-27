<script lang="ts">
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
}

let { search, list, onkeydown, ref = $bindable(), ...rest }: Props = $props();

function pressed(event: Pressed) {
	if (!inputMethodTakes(event)) onkeydown(event);
}
</script>

<input
	type="text"
	role="combobox"
	class="shrink-0 w-full px-3 py-2 bg-surface-raised border-b border-border text-body text-text focus:outline-hidden"
	aria-autocomplete="list"
	aria-expanded={list.open}
	aria-controls={list.open ? list.id : undefined}
	aria-activedescendant={list.active}
	bind:value={search.text}
	bind:this={ref}
	onkeydown={pressed}
	{...rest}
>
