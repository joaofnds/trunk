<script lang="ts">
import type { FileHistoryVisit } from "../../lib/history/file-history-visit.svelte.js";
import { onHistoryKeys } from "../../lib/history/history-keys.js";
import Row from "../../lib/ui/Row.svelte";
import HistoryVersion from "./HistoryVersion.svelte";

interface Props {
	visit: FileHistoryVisit;
	of: string;
	uncommittedRow: string | null;
	onshowcommit: (commit: string) => void;
}

const { visit, of, uncommittedRow, onshowcommit }: Props = $props();

const SECTION = "flex flex-col gap-1";
const TITLE = "px-3 text-small font-medium text-text-muted";
const LIST = "keyed-list flex flex-col focus-visible:outline-hidden";
const SUBJECT = "min-w-0 truncate text-callout text-text";

let list: HTMLDivElement | undefined = $state();

const chosenCommit = $derived(visit.chosenChange?.commit ?? null);
const onUncommitted = $derived(visit.onUncommitted);
const passedLocal = $derived(
	visit.steps.length > 0 && uncommittedRow === null && visit.changes.length > 0,
);

/** Hands the keys to the versions once they are listed, which a press does
 *  only after it answers. */
$effect(takeFocus);

$effect(() => {
	if (chosenCommit === null && !onUncommitted) return;

	list
		?.querySelector('[aria-selected="true"]')
		?.scrollIntoView({ block: "nearest" });
});

function takeFocus() {
	list?.focus({ preventScroll: true });
}
</script>

<div class={SECTION}>
	{#if passedLocal}
		<span class={TITLE} aria-hidden="true">Committed changes</span>
	{/if}
	<div
		bind:this={list}
		role="listbox"
		tabindex="0"
		aria-label="Versions of {of}"
		class={LIST}
		onkeydown={onHistoryKeys({ visit, onshowcommit })}
	>
		{#if uncommittedRow !== null}
			<Row
				variant="entry"
				role="option"
				tabindex={-1}
				selected={onUncommitted}
				onfocus={takeFocus}
				onclick={() => visit.showUncommitted()}
				><span class={SUBJECT}>{uncommittedRow}</span></Row
			>
		{/if}
		{#each visit.changes as change, at (change.commit)}
			<HistoryVersion
				{change}
				selected={at === visit.chosen}
				onfocus={takeFocus}
				onshow={() => void visit.show(change)}
				onshowcommit={() => onshowcommit(change.commit)}
			/>
		{/each}
	</div>
</div>
