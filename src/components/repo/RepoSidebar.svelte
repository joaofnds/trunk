<script lang="ts">
import { inertWhile } from "../../lib/inert-while.js";
import type { OpenMessageEditor } from "../../lib/refs/branch-menu.js";
import type { RemoteState } from "../../lib/remote/remote-state.svelte.js";
import type { RepoWorkspace } from "../../lib/repo/repo-workspace.svelte.js";
import type { DrawnPane } from "../../lib/repo/side-panes.svelte.js";
import Splitter from "../../lib/ui/Splitter.svelte";
import FileHistoryPanel from "../history/FileHistoryPanel.svelte";
import LazyView from "../LazyView.svelte";
import BranchSidebar from "../sidebar/BranchSidebar.svelte";
import type { repoPanels } from "./repo-panels.js";

interface Props {
	workspace: RepoWorkspace<unknown>;
	repoPath: string;
	remoteState: RemoteState;
	pane: DrawnPane;
	branchesCollapsed: boolean;
	reviewsCollapsed: boolean;
	panels: typeof repoPanels;
	onopenmessageeditor: OpenMessageEditor;
}

const {
	workspace,
	repoPath,
	remoteState,
	pane,
	branchesCollapsed,
	reviewsCollapsed,
	panels,
	onopenmessageeditor,
}: Props = $props();

const { review, signals, history } = $derived(workspace);
</script>

<!-- Review mode puts the reviews where the branches were, and a file's history
     goes where either was. The branches stay mounted under them, since the
     graph's first page waits on their read, and the reviews stay mounted under
     the history, so closing it returns to both as they were. -->
<div
	class="shrink-0 overflow-hidden grid"
	style:width="{pane.width}px"
	hidden={review.open || history.shown}
	{@attach inertWhile(branchesCollapsed)}
>
	<BranchSidebar
		{remoteState}
		onrefschange={(refs) => {
			workspace.headBranch = refs.local.find((branch) => branch.is_head)?.name;
		}}
		{repoPath}
		onrefreshed={() => signals.refreshAll()}
		onvisibilitychanged={(graph) => workspace.graph?.showGraph(graph)}
		onvisibilityresolved={() => {
			workspace.hiddenRefsKnown = true;
		}}
		repoListenerSettled={signals.listening}
		loadedRows={() => workspace.graph?.loadedRows() ?? 0}
		onrefnavigate={(name) => workspace.navigation.goToRef(name)}
		refreshSignal={signals.sidebar}
		refreshImmediately={signals.immediately}
		workingTreeDirty={workspace.dirtyCounts.total > 0}
		onopenrebaseeditor={(target) => workspace.rebase.open(target)}
		{onopenmessageeditor}
	/>
</div>
{#if review.open && !reviewsCollapsed}
	<div
		class="shrink-0 overflow-hidden flex flex-col"
		style:width="{pane.width}px"
		hidden={history.shown}
		bind:this={workspace.reviewList}
	>
		<LazyView load={panels.ReviewList} label="reviews">
			{#snippet children(ReviewList)}
				<ReviewList {repoPath} reviewComments={review.comments} />
			{/snippet}
		</LazyView>
	</div>
{/if}
{#if history.shown}
	<div
		class="shrink-0 overflow-hidden flex flex-col"
		style:width="{pane.width}px"
	>
		<FileHistoryPanel
			visit={history}
			uncommittedLabel={workspace.diffs.uncommittedLabel}
			onshowcommit={workspace.showInGraph}
		/>
	</div>
{/if}
<Splitter
	variant="pane"
	aria-label="Resize sidebar"
	value={pane.width}
	min={0}
	max={pane.max}
	onstep={(delta) => pane.step(delta)}
	ontoggle={() => pane.toggle()}
	onmousedown={(e) => pane.startResize(e)}
/>
