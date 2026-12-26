<script lang="ts">
import { pathKey } from "../../lib/files/file-status.js";
import type { DiffHistory } from "../../lib/history/diff-history.js";
import type { MergePicksStore } from "../../lib/merge/merge-picks.js";
import { panelKind } from "../../lib/repo/open-diffs.svelte.js";
import type { RepoWorkspace } from "../../lib/repo/repo-workspace.svelte.js";
import LazyView from "../LazyView.svelte";
import type { DiffContext } from "./pane-context.js";
import type { repoPanels } from "./repo-panels.js";

interface Props {
	workspace: RepoWorkspace;
	mergePicks: MergePicksStore;
	diffContext: DiffContext;
	panels: typeof repoPanels;
	onready: () => void;
}

const { workspace, mergePicks, diffContext, panels, onready }: Props = $props();

const { center, files, history, review } = $derived(workspace);
const { diffs, staging } = $derived(files);
const inFront = $derived(diffs.shown);

const diffHistory = $derived<DiffHistory>({
	showLastChange: (author, shown) => void history.showLastChange(author, shown),
	showBeforeChange: (author, shown) =>
		void history.showBeforeChange(author, shown),
	toggle: workspace.toggleFileHistory,
	shows: workspace.showsHistoryOf,
});

function close() {
	workspace.closeDiff();
	review.session.showPanel();
}
</script>

{#if inFront?.kind === "conflict"}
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
				filePath={inFront.path}
				unlistedDraft={staging.unlistedDrafts.includes(inFront.path)}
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
				file={diffs.file}
				listed={diffs.listed}
				commitDetail={diffs.commitDetail}
				comparison={diffs.comparison}
				selectedPath={diffs.path}
				diffKind={panelKind(inFront)}
				composerSession={review.composerFor(diffs.composerTarget)}
				composerTarget={diffs.composerTarget}
				emptyCommit={files.commit.empty}
				takesComments={workspace.takesComments({
					compare: diffs.compared,
					reviewMode: review.open,
				})}
				viewComments={workspace.diffComments}
				refreshToken={files.renderedReads}
				load={diffs}
				onloadfullfile={(path) => diffs.fullFile(pathKey(path))}
				onstagingaction={(path, side) =>
					staging.beginAction(pathKey(path), side)}
				onclose={close}
				backLabel={review.open ? "Review" : null}
				openAt={workspace.places.diffAt}
				history={diffHistory}
				onlinehistory={workspace.openHistory}
				headCommit={files.navigation.headOid}
			/>
		{/snippet}
	</LazyView>
{/if}
