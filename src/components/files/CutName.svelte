<script lang="ts">
import type { MiddleCut } from "../../lib/text-measure.js";
import PathMatchText from "./PathMatchText.svelte";

interface Props {
	cut: MiddleCut;
	/** The letters a filter matched, counted from the start of the path. */
	positions: readonly number[];
	nameStart: number;
}

const { cut, positions, nameStart }: Props = $props();

const tailOffset = $derived(nameStart + cut.head.length + cut.hidden.length);
</script>

{#if cut.hidden === ""}
	<PathMatchText text={cut.head} {positions} offset={nameStart} />
{:else}
	<span class="sr-only">{cut.head}{cut.hidden}{cut.tail}</span
	><span aria-hidden="true" data-testid="name-cut"
		><PathMatchText
			text={cut.head}
			{positions}
			offset={nameStart}
		/>…<PathMatchText text={cut.tail} {positions} offset={tailOffset} /></span
	>
{/if}
