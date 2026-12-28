<script lang="ts">
import type { MiddleCut } from "../../lib/text-measure.js";
import PathMatchText from "./PathMatchText.svelte";

interface Props {
	cut: MiddleCut;
	/** The letters a filter matched, counted from the start of the path. */
	positions: readonly number[];
	/** Where in the path the name starts. */
	offset: number;
}

const { cut, positions, offset }: Props = $props();

const tailOffset = $derived(offset + cut.head.length + cut.hidden.length);
</script>

{#if cut.hidden === ""}
	<PathMatchText text={cut.head} {positions} {offset} />
{:else}
	<span class="sr-only">{cut.head}{cut.hidden}{cut.tail}</span
	><span aria-hidden="true" data-testid="name-cut"
		><PathMatchText text={cut.head} {positions} {offset} />…<PathMatchText
			text={cut.tail}
			{positions}
			offset={tailOffset}
		/></span
	>
{/if}
