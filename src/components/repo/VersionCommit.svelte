<script lang="ts">
import type { CommitDetail } from "../../lib/command-replies.js";
import { fileKey } from "../../lib/files/file-status.js";
import { NOT_COUNTED } from "../../lib/files/line-counts.js";
import type { FileHistoryVisit } from "../../lib/history/file-history-visit.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import StatusLine from "../../lib/ui/StatusLine.svelte";
import LazyView from "./LazyView.svelte";
import type { CommitDetailContext } from "./pane-context.js";
import type { repoPanels } from "./repo-panels.js";

interface Props {
	commitDetail: CommitDetail | null;
	history: FileHistoryVisit;
	panels: typeof repoPanels;
	detailContext: CommitDetailContext;
	onjump: (oid: string) => void;
}

const BAND = "shrink-0 px-3 py-2 shadow-hairline";

const { commitDetail, history, panels, detailContext, onjump }: Props =
	$props();

const listed = $derived(history.changedFiles);
const failure = $derived(listed?.status === "failed" ? listed.message : null);
const files = $derived(listed?.status === "ready" ? listed.files : []);
</script>

<div class={[failure !== null && BAND]}>
	<StatusLine
		tone={failure === null ? undefined : "fault"}
		children={failure === null ? undefined : unlisted}
		action={failure === null ? undefined : retry}
	/>
</div>
{#if commitDetail}
	<LazyView load={panels.CommitDetail} label="version's commit">
		{#snippet children(CommitDetail)}
			<CommitDetail
				{...detailContext}
				{commitDetail}
				lineCounts={NOT_COUNTED}
				{files}
				selectedFile={history.version?.path ?? null}
				onfileselect={(path) => void history.showFile(path)}
				onclose={() => void history.backToDiff()}
				onfilehistory={(file) => void history.followFile(fileKey(file))}
				oncompareparent={null}
				steps={null}
				{onjump}
			/>
		{/snippet}
	</LazyView>
{/if}

{#snippet unlisted()}
	Could not list the commit's files: {failure}
{/snippet}

{#snippet retry()}
	<Button size="sm" onclick={() => void history.retryChangedFiles()}
		>Retry</Button
	>
{/snippet}
