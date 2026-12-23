<script lang="ts">
import type { FileHistoryVisit } from "../../lib/history/file-history-visit.svelte.js";
import { onHistoryKeys } from "../../lib/history/history-keys.js";
import Row from "../../lib/ui/Row.svelte";
import HistoryVersion from "./HistoryVersion.svelte";

interface Props {
	visit: FileHistoryVisit;
	/** What the listed versions are of. */
	of: string;
	/** Names the row that leads back to the diff of uncommitted work, above the
	 *  newest commit, or null where the history was opened from none. */
	uncommittedRow: string | null;
	onshowcommit: (commit: string) => void;
}

let { visit, of, uncommittedRow, onshowcommit }: Props = $props();

const SECTION = "flex flex-col gap-1";
const TITLE = "px-3 text-small font-medium text-text-muted";
const LIST = "keyed-list flex flex-col focus-visible:outline-hidden";
const SUBJECT = "min-w-0 truncate text-callout text-text";

let list: HTMLDivElement | undefined = $state();

/** Whether the press passed changes no commit holds yet, which the list
 *  leaves out, so its title says it lists committed changes. */
const passedLocal = $derived(
	visit.steps.length > 0 && uncommittedRow === null && visit.changes.length > 0,
);

/** Hands the keys to the versions once they are listed, which a press does
 *  only after it answers. */
$effect(() => {
	list?.focus();
});

$effect(() => {
	if (visit.chosen < 0 && !visit.onUncommitted) return;

	list
		?.querySelector('[aria-selected="true"]')
		?.scrollIntoView({ block: "nearest" });
});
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
				selected={visit.onUncommitted}
				onfocus={() => list?.focus()}
				onclick={() => visit.showUncommitted()}
				><span class={SUBJECT}>{uncommittedRow}</span></Row
			>
		{/if}
		{#each visit.changes as change, at (change.commit)}
			<HistoryVersion
				{change}
				selected={at === visit.chosen}
				onfocus={() => list?.focus()}
				onshow={() => void visit.show(change)}
				onshowcommit={() => onshowcommit(change.commit)}
			/>
		{/each}
	</div>
</div>
