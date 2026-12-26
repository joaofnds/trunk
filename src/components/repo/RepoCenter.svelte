<script lang="ts">
import { pathKey } from "../../lib/files/file-status.js";
import type { ColumnVisibility } from "../../lib/graph/column-visibility.js";
import { inertWhile } from "../../lib/inert-while.js";
import type { MergePicksStore } from "../../lib/merge/merge-picks.js";
import type { RemoteState } from "../../lib/remote/remote-state.svelte.js";
import type { RepoWorkspace } from "../../lib/repo/repo-workspace.svelte.js";
import type { WindowReview } from "../../lib/review/window-review.svelte.js";
import type { LoadedPreference } from "../../lib/settings/loaded-preference.svelte.js";
import CommitGraph from "../graph/CommitGraph.svelte";
import LazyView from "../LazyView.svelte";
import OpenFile from "./OpenFile.svelte";
import type { DiffContext } from "./pane-context.js";
import type { repoPanels } from "./repo-panels.js";

interface Props {
	workspace: RepoWorkspace;
	remoteState: RemoteState;
	mergePicks: MergePicksStore;
	diffContext: DiffContext;
	panels: typeof repoPanels;
	columnVisibility: LoadedPreference<ColumnVisibility>;
	tabActive: boolean;
	windowFocused: boolean;
	windowReview: WindowReview;
	onready: () => void;
}

const {
	workspace,
	remoteState,
	mergePicks,
	diffContext,
	panels,
	columnVisibility,
	tabActive,
	windowFocused,
	windowReview,
	onready,
}: Props = $props();

const { repoPath, diffPreferences, contentMode, oncontentmodechange } =
	$derived(diffContext);
const { center, changes, files, review, reviewJumps } = $derived(workspace);
const { commit, diffs, navigation } = $derived(files);
</script>

<!-- What a view covers stays mounted under it, hidden and inert, so closing the
     cover returns to the scroll position and the selection the reader left. -->
<div class="stacked flex-1 overflow-hidden">
	<div
		class="stacked"
		class:invisible={center.showsVersion}
		{@attach inertWhile(center.showsVersion)}
	>
		{#if review.entered}
			<div class="flex flex-col overflow-hidden" hidden={!center.showsReview}>
				<LazyView
					{onready}
					active={center.reviewVisible}
					load={panels.ReviewPanel}
					label="review"
				>
					{#snippet children(ReviewPanel)}
						<ReviewPanel
							{repoPath}
							reviewComments={review.comments}
							threadFilter={windowReview.threadFilter}
							onthreadfilterchange={(filter) => {
								windowReview.threadFilter = filter;
							}}
							editorSessionForThread={review.panelEditor}
							editorNoteSessionFor={review.noteEditor}
							onJump={(thread) => reviewJumps.toThread(thread)}
							onJumpToCommit={workspace.followCommit}
							oncommentonfile={() => void workspace.finder.open("comment")}
							onopenfile={(path) => void files.current(pathKey(path))}
							headBranch={workspace.refs.headBranch}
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
		{#if diffs.open}
			<div
				class:invisible={center.showsReview}
				{@attach inertWhile(center.showsReview)}
			>
				<OpenFile {workspace} {mergePicks} {diffContext} {panels} {onready} />
			</div>
		{/if}
		<div
			class:invisible={center.coversGraph}
			{@attach inertWhile(center.coversGraph)}
		>
			<CommitGraph
				{onready}
				{remoteState}
				bind:this={workspace.graph}
				{repoPath}
				pages={workspace.graphPages}
				headBranch={workspace.refs.headBranch}
				oncommitselect={(oid, click) => navigation.click(oid, click)}
				oncomparecommits={(commits) => navigation.compareCommits(commits)}
				oncommitnavigate={(oid) => navigation.select(oid)}
				onsearchleave={() => workspace.wayBack.leave()}
				snapshotNavigationIntent={() => navigation.intent()}
				wipMessage={workspace.drafts.form.draft.subject.trim()}
				wipStats={workspace.wipStats}
				onWipClick={workspace.showUncommitted}
				onFocusDraftSummary={workspace.focusDraftSummary}
				draftSummaryFocused={workspace.drafts.form.draftSummaryFocused}
				{changes}
				selectedCommitOid={commit.oid}
				navigationCommitOid={commit.requestedOid}
				onopenrebaseeditor={(target) => workspace.rebase.open(target)}
				onopenmessageeditor={workspace.editMessage}
				tabActive={tabActive && !center.coversGraph}
				{columnVisibility}
				commentTallies={review.tallies}
				reviewComments={review.comments}
				compareOids={navigation.compared}
			/>
		</div>
	</div>
	{#if center.showsVersion && !center.showsRebase}
		<div>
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
