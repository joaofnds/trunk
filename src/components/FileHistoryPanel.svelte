<script lang="ts">
import { displayPath } from "../lib/files/file-status.js";
import type { FileHistoryVisit } from "../lib/history/file-history-visit.svelte.js";
import { historyNames } from "../lib/history/history-naming.js";
import { isReading } from "../lib/history/history-notice.js";
import Button from "../lib/ui/Button.svelte";
import HistoryBar from "./history/HistoryBar.svelte";
import HistoryStatus from "./history/HistoryStatus.svelte";
import HistoryVersions from "./history/HistoryVersions.svelte";

interface Props {
	visit: FileHistoryVisit;
	/** What the diff the history was opened from shows that no commit holds, as
	 *  the list names it above the commits, or null where it shows a commit's. */
	uncommittedLabel?: string | null;
	/** Shows a version's commit in the graph. */
	onshowcommit: (commit: string) => void;
}

let { visit, uncommittedLabel = null, onshowcommit }: Props = $props();

const PANEL = "history flex size-full min-h-0 flex-col bg-surface";
const SCROLL = "flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-2 py-2";
const OLDER = "flex justify-center py-2";
const END = "flex justify-center py-2 text-small text-text-muted";

const names = $derived(historyNames(visit));
/** The oldest change is listed once the history is read and no page is left. */
const whole = $derived(
	visit.status?.status === "ready" && !visit.more && visit.changes.length > 0,
);
const uncommittedRow = $derived(
	visit.fromUncommitted && visit.changes.length > 0 ? uncommittedLabel : null,
);
/** Names the version the reader moved to, for a screen reader, which hears
 *  nothing else when the arrows step the list. */
const news = $derived.by(() => {
	const change = visit.chosenChange;
	if (change === null)
		return visit.onUncommitted && uncommittedRow !== null
			? `${uncommittedRow}.`
			: "";

	const listed = `${visit.changes.length}${visit.more ? "+" : ""}`;
	return `${change.summary}. ${displayPath(change.path)}. Version ${visit.chosen + 1} of ${listed}.`;
});
</script>

<!-- A file's history, newest first, through its renames. A press on a row
     shows the file as that change left it, and the arrows step to the next
     version either way. -->
<section aria-label={names.title} class={PANEL}>
	<HistoryBar
		{names}
		start={visit.file?.commit ?? null}
		onclose={() => visit.close()}
	/>
	<div class={SCROLL}>
		{#if visit.file !== null}
			<HistoryVersions
				{visit}
				of={names.versions}
				{uncommittedRow}
				{onshowcommit}
			/>
		{/if}
		{#if visit.more}
			<span class={OLDER}>
				<Button
					size="sm"
					busy={isReading(visit)}
					onclick={() => void visit.loadOlder()}
					>Show older changes</Button
				>
			</span>
		{:else if whole}
			<span class={END}>Beginning of {names.title.toLowerCase()}</span>
		{/if}
		<HistoryStatus {visit} words={names} />
	</div>
	<span class="sr-only" aria-live="polite">{news}</span>
</section>

<style>
.history {
	container: file-history / inline-size;
}
</style>
