<script lang="ts">
import { pathKey } from "../../lib/files/file-status.js";
import { inertWhile } from "../../lib/inert-while.js";
import type { MergePicksStore } from "../../lib/merge/merge-picks.js";
import type { OpenMessageEditor } from "../../lib/refs/branch-menu.js";
import type { RemoteState } from "../../lib/remote/remote-state.svelte.js";
import type { RepoWorkspace } from "../../lib/repo/repo-workspace.svelte.js";
import type { ThreadFilter } from "../../lib/types.js";
import CommitGraph from "../graph/CommitGraph.svelte";
import LazyView from "../LazyView.svelte";
import OpenFile from "./OpenFile.svelte";
import type { DiffContext } from "./pane-context.js";
import type { repoPanels } from "./repo-panels.js";

interface Props {
	workspace: RepoWorkspace<unknown>;
	remoteState: RemoteState;
	mergePicks: MergePicksStore;
	diffContext: DiffContext;
	panels: typeof repoPanels;
	tabActive: boolean;
	windowFocused: boolean;
	threadFilter: ThreadFilter;
	onthreadfilterchange: (filter: ThreadFilter) => void;
	/** Whether the user is typing the subject of the next commit. */
	draftSummaryFocused: boolean;
	onopenmessageeditor: OpenMessageEditor;
	onready: () => void;
}

const {
	workspace,
	remoteState,
	mergePicks,
	diffContext,
	panels,
	tabActive,
	windowFocused,
	threadFilter,
	onthreadfilterchange,
	draftSummaryFocused,
	onopenmessageeditor,
	onready,
}: Props = $props();

const { repoPath, diffPreferences, contentMode, oncontentmodechange } =
	$derived(diffContext);
const { center, dirtyCounts, navigation, review, reviewJumps, signals } =
	$derived(workspace);
</script>

<!-- What a view covers stays mounted under it, hidden and inert, so closing the
     cover returns to the scroll position and the selection the reader left. -->
<div class="flex-1 overflow-hidden relative">
	<div
		class="absolute inset-0"
		class:invisible={center.showsVersion}
		{@attach inertWhile(center.showsVersion)}
	>
		{#if review.entered}
			<div
				class="flex flex-col h-full min-h-0 overflow-hidden"
				hidden={!center.showsReview}
			>
				<LazyView
					{onready}
					active={center.reviewVisible}
					load={panels.ReviewPanel}
					label="review"
				>
					{#snippet children(ReviewPanel)}
						<ReviewPanel
							{repoPath}
							session={review.session}
							reviewComments={review.comments}
							{threadFilter}
							{onthreadfilterchange}
							editorSessionForThread={review.panelEditor}
							editorNoteSessionFor={review.noteEditor}
							onJump={(thread) => reviewJumps.toThread(thread)}
							onJumpToCommit={workspace.followCommit}
							oncommentonfile={() => void workspace.finder.open("comment")}
							onopenfile={(path) => void workspace.files.current(pathKey(path))}
							headBranch={workspace.headBranch ?? null}
							{tabActive}
							shown={center.showsReview}
							keysActive={center.reviewVisible && !center.showsVersion}
							{windowFocused}
							reviewList={workspace.reviewList}
						/>
					{/snippet}
				</LazyView>
			</div>
		{/if}
		{#if workspace.diffs.open}
			<div
				class="absolute inset-0"
				class:invisible={center.showsReview}
				{@attach inertWhile(center.showsReview)}
			>
				<OpenFile {workspace} {mergePicks} {diffContext} {panels} {onready} />
			</div>
		{/if}
		<div
			class="absolute inset-0"
			class:invisible={center.coversGraph}
			{@attach inertWhile(center.coversGraph)}
		>
			<CommitGraph
				{onready}
				{remoteState}
				bind:this={workspace.graph}
				{repoPath}
				headBranch={workspace.headBranch}
				oncommitselect={(oid, modifiers) => navigation.click(oid, modifiers)}
				oncomparecommits={(base, target) =>
					navigation.compareCommits(base, target)}
				oncommitnavigate={(oid) => navigation.select(oid)}
				onsearchleave={() => workspace.wayBack.leave()}
				snapshotNavigationIntent={() => navigation.intent()}
				oncommitschange={(rows, hasMore) => navigation.showRows(rows, hasMore)}
				wipCount={dirtyCounts.total}
				wipMessage={workspace.drafts.form.draft.subject.trim()}
				wipStats={dirtyCounts.byChange}
				onWipClick={workspace.showUncommitted}
				onFocusDraftSummary={workspace.focusDraftSummary}
				{draftSummaryFocused}
				refreshSignal={signals.graph}
				consumedRefreshSignal={signals.consumedGraph}
				onrefreshconsumed={(signal) => signals.consumeGraph(signal)}
				wipRefreshSignal={signals.worktree}
				cachedGraphRevision={signals.graphRevision}
				refreshImmediately={signals.immediately}
				selectedCommitOid={workspace.commit.oid}
				navigationCommitOid={workspace.commit.requestedOid}
				onopenrebaseeditor={(target) => workspace.rebase.open(target)}
				{onopenmessageeditor}
				tabActive={tabActive && !center.coversGraph}
				commentTallies={review.tallies.byCommit}
				reviewComments={review.comments}
				compareOids={navigation.compared}
				visibilityResolved={workspace.hiddenRefsKnown}
				repoListenerSettled={signals.listening}
			/>
		</div>
	</div>
	{#if center.showsVersion && !center.showsRebase}
		<div class="absolute inset-0">
			<LazyView load={panels.FileVersionView} label="file version">
				{#snippet children(FileVersionView)}
					<FileVersionView
						bind:this={workspace.versionView}
						visit={workspace.history}
						read={workspace.version}
						{repoPath}
						{diffPreferences}
						{contentMode}
						{oncontentmodechange}
						resumeAt={workspace.places.versionAt}
						reviewFilter={diffContext.reviewFilter}
						keysActive={tabActive}
					/>
				{/snippet}
			</LazyView>
		</div>
	{/if}
</div>
