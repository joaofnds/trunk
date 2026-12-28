<script lang="ts">
import { THREAD_PRESETS } from "../../lib/review/review-filter.js";
import type { ShownThreads } from "../../lib/review/shown-threads.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import ButtonGroup from "../../lib/ui/ButtonGroup.svelte";
import ListFilter from "../ListFilter.svelte";

const { threads }: { threads: ShownThreads } = $props();

let search = $state<ListFilter>();

export function focus() {
	search?.focus();
}
</script>

<div
	class="tools ml-auto flex max-w-full flex-wrap items-center justify-end gap-2"
>
	<div class="search flex min-w-0">
		<ListFilter
			label="Filter threads"
			bind:query={threads.text}
			bind:this={search}
		/>
	</div>
	<ButtonGroup size="base">
		{#each THREAD_PRESETS as { id, label, filter } (id)}
			<Button
				joined
				size="base"
				aria-pressed={threads.preset === id}
				onclick={() => threads.filterBy(filter)}
			>
				{label}
				<span class="tabular-nums">{threads.countIn(filter.states)}</span>
			</Button>
		{/each}
	</ButtonGroup>
</div>

<style>
.tools:has(:global(input)) {
	flex: 1 1 calc(96 * var(--u));
}
.search:has(:global(input)) {
	flex: 1 1 16ch;
}
</style>
