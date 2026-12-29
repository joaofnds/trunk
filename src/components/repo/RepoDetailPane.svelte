<script lang="ts">
import type { MergePicksStore } from "../../lib/merge/merge-picks.js";
import { inertWhile } from "../../lib/repo/inert-while.js";
import type { RepoWorkspace } from "../../lib/repo/repo-workspace.svelte.js";
import type { DrawnPane } from "../../lib/repo/side-panes.svelte.js";
import Splitter from "../../lib/ui/Splitter.svelte";
import MergeDraftRecovery from "../merge/MergeDraftRecovery.svelte";
import StagingPanel from "../staging/StagingPanel.svelte";
import CommitPane from "./CommitPane.svelte";
import type { CommitDetailContext } from "./pane-context.js";
import type { CommitDetailPanel, repoPanels } from "./repo-panels.js";
import VersionCommit from "./VersionCommit.svelte";

interface Props {
	workspace: RepoWorkspace;
	repoPath: string;
	mergePicks: MergePicksStore;
	pane: DrawnPane;
	tabActive: boolean;
	panels: typeof repoPanels;
	DetailPanel: CommitDetailPanel | null;
	detailContext: CommitDetailContext;
}

const {
	workspace,
	repoPath,
	mergePicks,
	pane,
	tabActive,
	panels,
	DetailPanel,
	detailContext,
}: Props = $props();

const { center, files, review } = $derived(workspace);
const staging = $derived(files.staging);
const showsVersion = $derived(center.showsVersion && !center.showsRebase);
</script>

<Splitter
	variant="pane"
	aria-label="Resize detail pane"
	value={pane.width}
	min={0}
	max={pane.max}
	hidden={review.open}
	onstep={(delta) => pane.step(delta)}
	ontoggle={() => pane.toggle()}
	onmousedown={(event) => pane.startResize(event)}
/>
<div
	class="stacked shrink-0 overflow-hidden"
	style:width="{pane.width}px"
	hidden={review.open}
	{@attach inertWhile(pane.collapsed)}
>
	<div
		class="flex flex-col overflow-hidden"
		class:invisible={showsVersion}
		{@attach inertWhile(showsVersion)}
	>
		<CommitPane
			commit={files.commit}
			comparison={files.comparison}
			navigation={files.navigation}
			{panels}
			{DetailPanel}
			{detailContext}
			stepKeys={tabActive && !review.open && !center.showsRebase}
			onfilehistory={workspace.openFileHistory}
		>
			{#if workspace.drafts.commit.loaded}
				<MergeDraftRecovery
					paths={staging.unlistedDrafts}
					onrecover={(path) => staging.open(path, "conflicted")}
				/>
				<StagingPanel
					{mergePicks}
					bind:this={workspace.stagingPanel}
					{repoPath}
					workingTree={workspace.workingTree}
					currentBranch={workspace.refs.headBranch}
					detached={workspace.refs.list.detachedHead !== null}
					commitFormSession={workspace.drafts.form}
					onfileselect={(path, kind) => staging.open(path, kind)}
					onfileadvance={(path, kind) => staging.advanceFrom(path, kind)}
					selected={staging.selected}
					treeViewEnabled={workspace.treeView}
					ontreeviewtoggle={workspace.toggleTreeView}
					onopenmessageeditor={workspace.editMessage}
					snapshots={review.comments.snapshots}
					commentTallies={review.tallies.byFile}
					onfilehistory={workspace.openFileHistory}
				/>
			{/if}
		</CommitPane>
	</div>
	{#if showsVersion}
		<div class="flex flex-col">
			<VersionCommit
				commitDetail={workspace.version.commitDetail}
				history={workspace.history}
				{panels}
				{detailContext}
				onjump={workspace.followCommit}
			/>
		</div>
	{/if}
</div>
