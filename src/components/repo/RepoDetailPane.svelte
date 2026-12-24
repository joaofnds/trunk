<script lang="ts">
import type { FileKey } from "../../lib/files/file-status.js";
import { inertWhile } from "../../lib/inert-while.js";
import type { MergePicksStore } from "../../lib/merge/merge-picks.js";
import type { OpenMessageEditor } from "../../lib/refs/branch-menu.js";
import type { RepoWorkspace } from "../../lib/repo/repo-workspace.svelte.js";
import type { DrawnPane } from "../../lib/repo/side-panes.svelte.js";
import type { StagingFile } from "../../lib/staging/working-tree-file.js";
import Splitter from "../../lib/ui/Splitter.svelte";
import CommitPane from "../commit/CommitPane.svelte";
import VersionCommit from "../history/VersionCommit.svelte";
import MergeDraftRecovery from "../merge/MergeDraftRecovery.svelte";
import StagingPanel from "../staging/StagingPanel.svelte";
import type { CommitDetailContext } from "./pane-context.js";
import type { CommitDetailPanel, repoPanels } from "./repo-panels.js";

interface Props {
	workspace: RepoWorkspace<CommitDetailPanel>;
	repoPath: string;
	mergePicks: MergePicksStore;
	pane: DrawnPane;
	collapsed: boolean;
	tabActive: boolean;
	panels: typeof repoPanels;
	detailContext: CommitDetailContext;
	onopenmessageeditor: OpenMessageEditor;
	/** Told whether the user is typing the subject of the next commit. */
	ondraftsummaryfocuschange: (focused: boolean) => void;
}

const {
	workspace,
	repoPath,
	mergePicks,
	pane,
	collapsed,
	tabActive,
	panels,
	detailContext,
	onopenmessageeditor,
	ondraftsummaryfocuschange,
}: Props = $props();

const { center, review, staging } = $derived(workspace);
const showsVersion = $derived(center.showsVersion && !center.showsRebase);

/** Opens the next file once `path` has left the list it was opened from. */
function advanceFrom(path: FileKey, kind: StagingFile["kind"]) {
	const open = workspace.stagingFile;
	if (open?.path === path && open.kind === kind)
		staging.advanceFrom(path, kind);
}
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
	{@attach inertWhile(collapsed)}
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
					currentBranch={workspace.headBranch}
					commitFormSession={workspace.drafts.form}
					onfileselect={(path, kind) => staging.open(path, kind)}
					{ondraftsummaryfocuschange}
					onfileadvance={advanceFrom}
					selected={workspace.stagingFile}
					onstatuschange={(status) => staging.follow(status)}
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
