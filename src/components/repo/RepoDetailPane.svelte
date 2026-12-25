<script lang="ts">
import { inertWhile } from "../../lib/inert-while.js";
import type { MergePicksStore } from "../../lib/merge/merge-picks.js";
import type { OpenMessageEditor } from "../../lib/message-editor.js";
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
	onopenmessageeditor: OpenMessageEditor;
	ondraftsummaryfocuschange: (focused: boolean) => void;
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
	onopenmessageeditor,
	ondraftsummaryfocuschange,
}: Props = $props();

const { center, review, staging } = $derived(workspace);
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
	onmousedown={(e) => pane.startResize(e)}
/>
<div
	class="relative shrink-0 overflow-hidden flex flex-col"
	style:width="{pane.width}px"
	hidden={review.open}
	{@attach inertWhile(pane.collapsed)}
>
	<div
		class="flex min-h-0 flex-1 flex-col overflow-hidden"
		class:invisible={showsVersion}
		{@attach inertWhile(showsVersion)}
	>
		<CommitPane
			commit={workspace.commit}
			comparison={workspace.comparison}
			navigation={workspace.navigation}
			{panels}
			{DetailPanel}
			{detailContext}
			pagerKeys={tabActive && !review.open && !center.showsRebase}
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
					commitFormSession={workspace.drafts.form}
					onfileselect={(path, kind) => staging.open(path, kind)}
					{ondraftsummaryfocuschange}
					onfileadvance={(path, kind) => staging.advanceFrom(path, kind)}
					selected={workspace.stagingFile}
					treeViewEnabled={workspace.treeView}
					ontreeviewtoggle={workspace.toggleTreeView}
					{onopenmessageeditor}
					snapshots={review.comments.snapshots}
					commentTallies={review.tallies.byFile}
					onfilehistory={workspace.openFileHistory}
				/>
			{/if}
		</CommitPane>
	</div>
	{#if showsVersion}
		<div class="absolute inset-0 flex flex-col">
			<VersionCommit
				commitDetail={workspace.version.content?.detail ?? null}
				history={workspace.history}
				{panels}
				{detailContext}
				onjump={workspace.followCommit}
			/>
		</div>
	{/if}
</div>
