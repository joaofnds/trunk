<script lang="ts">
import type { FileHistoryVisit } from "../../lib/history/file-history-visit.svelte.js";
import type { HistoryWords } from "../../lib/history/history-naming.js";
import { historyNotice } from "../../lib/history/history-notice.js";
import Button from "../../lib/ui/Button.svelte";
import StatusLine from "../../lib/ui/StatusLine.svelte";

interface Props {
	visit: FileHistoryVisit;
	words: HistoryWords;
}

let { visit, words }: Props = $props();

/** Inset as the rows are, and out of the layout while silent. */
const BESIDE_ROWS = "px-3";
const ALONE = "flex flex-1 items-center justify-center px-3 py-6";
const SILENT = "contents";

const notice = $derived(historyNotice(visit, words));
const place = $derived.by(() => {
	if (notice === null) return SILENT;

	return visit.changes.length === 0 ? ALONE : BESIDE_ROWS;
});
</script>

<!-- How the reading of the history stands, in the middle of the pane while
     nothing is listed around it. -->
<div class={place}>
	<StatusLine
		tone={notice?.tone}
		children={notice === null ? undefined : told}
		action={notice?.retries ? retry : undefined}
	/>
</div>

{#snippet told()}
	{notice?.text}
{/snippet}

{#snippet retry()}
	<Button size="sm" onclick={() => void visit.retry()}>Retry</Button>
{/snippet}
