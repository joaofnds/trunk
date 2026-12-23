<script lang="ts">
import type { CommitDetail } from "../../lib/command-replies.js";
import { fileKey } from "../../lib/files/file-status.js";
import type { FileHistoryVisit } from "../../lib/history/file-history-visit.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import StatusLine from "../../lib/ui/StatusLine.svelte";
import LazyView from "../LazyView.svelte";
import type { CommitDetailContext } from "../repo/pane-context.js";
import type { repoPanels } from "../repo/repo-panels.js";

interface Props {
	/** The commit a file's version on show comes from, once it is read. */
	commitDetail: CommitDetail | null;
	history: FileHistoryVisit;
	panels: typeof repoPanels;
	detailContext: CommitDetailContext;
	/** Follows a link to a parent, which leaves the version. */
	onjump: (oid: string) => void;
}

const { commitDetail, history, panels, detailContext, onjump }: Props =
	$props();

const listed = $derived(history.changedFiles);
const files = $derived(listed?.status === "ready" ? [...listed.files] : []);
</script>

{#if listed?.status === "failed"}
	<div class="shrink-0 px-3 py-2 shadow-hairline">
		<StatusLine tone="fault">
			Could not list the commit's files: {listed.message}
			{#snippet action()}
				<Button size="sm" onclick={() => void history.retryChangedFiles()}
					>Retry</Button
				>
			{/snippet}
		</StatusLine>
	</div>
{/if}
{#if commitDetail}
	<LazyView load={panels.CommitDetail} label="version's commit">
		{#snippet children(CommitDetail)}
			<CommitDetail
				{...detailContext}
				{commitDetail}
				fileDiffs={files}
				selectedFile={history.version?.path ?? null}
				onfileselect={(path) => void history.showFile(path)}
				onclose={() => void history.backToDiff()}
				onfilehistory={(file) => void history.followFile(fileKey(file))}
				{onjump}
				pagerKeys={false}
			/>
		{/snippet}
	</LazyView>
{/if}
