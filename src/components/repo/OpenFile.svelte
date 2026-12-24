<script lang="ts">
import { pathKey } from "../../lib/files/file-status.js";
import type { MergePicksStore } from "../../lib/merge/merge-picks.js";
import type { RepoWorkspace } from "../../lib/repo/repo-workspace.svelte.js";
import LazyView from "../LazyView.svelte";
import type { DiffContext } from "./pane-context.js";
import type { repoPanels } from "./repo-panels.js";

interface Props {
	workspace: RepoWorkspace<unknown>;
	mergePicks: MergePicksStore;
	diffContext: DiffContext;
	panels: typeof repoPanels;
	onready: () => void;
}

const { workspace, mergePicks, diffContext, panels, onready }: Props = $props();

const { center, diffs, history, review, staging } = $derived(workspace);
const conflicted = $derived(
	workspace.stagingFile?.kind === "conflicted" ? workspace.stagingFile : null,
);

function close() {
	workspace.closeDiff();
	if (review.open) review.session.showPanel();
}
</script>

{#if conflicted}
	{@const { path } = conflicted}
	<LazyView
		active={!center.showsReview}
		{onready}
		load={panels.MergeEditor}
		label="merge editor"
	>
		{#snippet children(MergeEditor)}
			<MergeEditor
				diffPreferences={diffContext.diffPreferences}
				keysActive={center.diffHasKeys}
				repoPath={diffContext.repoPath}
				filePath={path}
				unlistedDraft={staging.unlistedDrafts.includes(path)}
				onclose={close}
				onresolved={() => staging.advanceFromResolved()}
				picks={mergePicks}
			/>
		{/snippet}
	</LazyView>
{:else}
	<LazyView
		{onready}
		active={!center.showsReview}
		load={panels.DiffPanel}
		label="diff"
	>
		{#snippet children(DiffPanel)}
			<DiffPanel
				bind:this={workspace.diffView}
				{...diffContext}
				keysActive={center.diffHasKeys}
				fileDiffs={diffs.files}
				commitDetail={diffs.commitDetail}
				compareBaseOid={diffs.compareBaseOid}
				selectedPath={diffs.path}
				diffKind={diffs.kind}
				composerSession={review.composerFor(diffs.composerTarget)}
				composerTarget={diffs.composerTarget}
				emptyCommit={workspace.commit.empty}
				takesComments={workspace.takesComments({
					compare: diffs.compared,
					reviewMode: review.open,
				})}
				viewComments={workspace.diffComments}
				refreshToken={workspace.renderedReads}
				loading={diffs.loading}
				payloadStale={diffs.payloadStale}
				superseded={diffs.superseded}
				loadError={diffs.error}
				onloadfullfile={(path) => diffs.fullFile(pathKey(path))}
				onretry={() => void diffs.retry()}
				onstagingaction={(path, side) =>
					staging.beginAction(pathKey(path), side)}
				onclose={close}
				backLabel={review.open ? "Review" : null}
				openAt={workspace.places.diffAt}
				onopencredit={(author, shown) =>
					void history.showLastChange(author, shown)}
				onopenbefore={(author, shown) =>
					void history.showBeforeChange(author, shown)}
				onfilehistory={workspace.toggleFileHistory}
				fileHistoryOpen={workspace.showsHistoryOf}
				onlinehistory={workspace.openHistory}
				headCommit={workspace.navigation.headOid}
			/>
		{/snippet}
	</LazyView>
{/if}
