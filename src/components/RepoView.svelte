<script lang="ts">
import { untrack } from "svelte";

import { openFocusedFind } from "../lib/find-scope.js";
import { inertWhile } from "../lib/inert-while.js";
import { onMenuCommand } from "../lib/menu-command.js";
import { mergeDraftBlocker } from "../lib/merge-picks.js";
import {
	leftPaneWidthPreference,
	rightPaneWidthPreference,
} from "../lib/pane-preferences.js";
import type { RemoteState } from "../lib/remote-state.svelte.js";
import {
	RepoWorkspace,
	type RepoWorkspaceView,
} from "../lib/repo-workspace.svelte.js";
import { badgeFor } from "../lib/review-filter.js";
import {
	createSidePanes,
	reportPaneLayoutUnsaved,
} from "../lib/side-panes.svelte.js";
import { clearErrorsSaying } from "../lib/toast.svelte.js";
import type { ContentMode, ReviewTone, ThreadFilter } from "../lib/types.js";
import FileFinder from "./FileFinder.svelte";
import InteractiveRebase from "./InteractiveRebase.svelte";
import MachineBand from "./MachineBand.svelte";
import MessageEditor from "./MessageEditor.svelte";
import PushRecoveryPrompt from "./PushRecoveryPrompt.svelte";
import type { CommitDetailContext, DiffContext } from "./pane-context.js";
import RepoCenter from "./repo/RepoCenter.svelte";
import RepoDetailPane from "./repo/RepoDetailPane.svelte";
import RepoSidebar from "./repo/RepoSidebar.svelte";
import { repoPanels } from "./repo-panels.js";

interface Props extends RepoWorkspaceView {
	/** How each view the tab draws on demand is loaded. */
	panels?: typeof repoPanels;
	remoteState: RemoteState;
	leftPaneWidth: number;
	leftPaneCollapsed: boolean;
	reviewLeftPaneCollapsed: boolean;
	rightPaneWidth: number;
	/** Whether the window has focus, so the review panel can tell the user is
	 *  looking at the replies it shows. */
	windowFocused: boolean;
	/** A view is drawn. */
	onready: () => void;
	/** Asks for another thread filter, from the panel's presets and counts. */
	onthreadfilterchange: (filter: ThreadFilter) => void;
	oncontentmodechange: (mode: ContentMode) => void;
	/** Told whether the center shows the review panel or a diff over it, so the
	 *  toolbar's Review button lights only for the panel. */
	onreviewpanelshowingchange: (showing: boolean) => void;
	/** Told what the toolbar's badges count: the comments on the view in front,
	 *  and every comment of the active review. */
	oncommentcountschange: (counts: {
		view: number;
		total: number;
		viewTone: ReviewTone | null;
		totalTone: ReviewTone | null;
	}) => void;
	/** Told the commit the graph shows as HEAD, or null before it shows one, so
	 *  Undo takes back the commit the user sees. */
	onshownheadchange: (oid: string | null) => void;
	onleftpanecollapsedchange: (collapsed: boolean) => void;
	onleftpanewidthchange: (width: number) => void;
	onrightpanewidthchange: (width: number) => void;
}

const props: Props = $props();
const { repoPath, tabActive, mergePicks, remoteState, onready } =
	$derived(props);
const panels = $derived(props.panels ?? repoPanels);

// `props` stays live, so the workspace reads each prop as it is now.
const workspace = untrack(() => new RepoWorkspace(props, panels));
const { center, keys, rebase, review } = workspace;

let root: HTMLDivElement;
let messageEditor: MessageEditor;
let messageTitle = $state("");
let draftSummaryFocused = $state(false);

const sidePanes = createSidePanes({
	view: () => {
		if (center.showsRebase) return "rebase";
		return review.open ? "review" : "main";
	},
	listsHistory: () => workspace.history.shown,
	sidebar: {
		width: () => props.leftPaneWidth,
		collapsed: () =>
			review.open ? props.reviewLeftPaneCollapsed : props.leftPaneCollapsed,
		onwidthchange: (width) => props.onleftpanewidthchange(width),
		oncollapsedchange: (collapsed) =>
			props.onleftpanecollapsedchange(collapsed),
		store: (width) =>
			void leftPaneWidthPreference.save(width).catch(reportPaneLayoutUnsaved),
	},
	detailPane: {
		width: () => props.rightPaneWidth,
		collapsed: () => props.rightPaneCollapsed,
		onwidthchange: (width) => props.onrightpanewidthchange(width),
		oncollapsedchange: (collapsed) =>
			props.onrightpanecollapsedchange(collapsed),
		store: (width) =>
			void rightPaneWidthPreference.save(width).catch(reportPaneLayoutUnsaved),
	},
});

const diffContext: DiffContext = $derived({
	repoPath,
	diffPreferences: props.diffPreferences,
	contentMode: props.contentMode,
	oncontentmodechange: props.oncontentmodechange,
	reviewFilter: workspace.reviewFilter,
	activeReviewId: review.comments.activeReviewId,
	activeReview: review.comments.activeReview,
	editorSessionForThread: review.diffEditor,
});
const detailContext: CommitDetailContext = $derived({
	repoPath,
	reviewComments: review.comments,
	reviewFilter: workspace.reviewFilter,
	commentCounts: review.counts.byFile,
	commentTallies: review.counts.tallyByFile,
	activeReviewId: review.comments.activeReviewId,
	editorSessionForThread: review.commitNoteEditor,
	editorDraftFor: review.draftEditor,
	treeViewEnabled: workspace.treeView,
	ontreeviewtoggle: workspace.toggleTreeView,
});

onMenuCommand("search-toggle", "Find", () => {
	if (tabActive && !openFocusedFind(root)) workspace.openFind();
});
onMenuCommand("file-history-find", "File History", () => {
	void workspace.finder.open("history");
});

$effect(() => {
	if (tabActive && review.open)
		props.onreviewpanelshowingchange(center.showsReview);
});

// The callback writes the state it is read from, so an effect that tracked it
// would run without end.
$effect(() => {
	const view = badgeFor(workspace.commentsInFront, workspace.reviewFilter);
	const total = badgeFor(review.comments.threads, props.threadFilter);
	untrack(() =>
		props.oncommentcountschange({
			view: view.count,
			total: total.count,
			viewTone: view.tone,
			totalTone: total.tone,
		}),
	);
});

$effect(() => {
	const oid = workspace.navigation.headOid;
	untrack(() => props.onshownheadchange(oid));
});

// A close the merge drafts blocked says which. The warning goes once it no
// longer lists the drafts there are.
$effect(() => {
	const reason = mergeDraftBlocker(
		mergePicks,
		repoPath,
		"closing this repository",
	);
	if (reason) return () => clearErrorsSaying(reason);
});

function writeMessage(text: string, title: string): Promise<string | null> {
	messageTitle = title;
	return messageEditor.open(text);
}
</script>

<svelte:window onkeydown={keys.press} onmouseup={keys.releaseMouse} />

<div
	class="flex-1 overflow-hidden flex flex-col"
	bind:this={root}
	{@attach inertWhile(!tabActive)}
>
	<MachineBand {repoPath} />
	<PushRecoveryPrompt
		{repoPath}
		{remoteState}
		refreshSignal={workspace.signals.repository}
	/>
	<main
		class="flex-1 overflow-hidden flex relative"
		{@attach sidePanes.observeRow}
	>
		<!-- The graph and the panes stay mounted under the rebase editor, so leaving it
		     returns to the rows, scroll position and selection the user left. -->
		<div
			class="flex flex-1 overflow-hidden"
			class:invisible={center.showsRebase}
			{@attach inertWhile(center.showsRebase)}
		>
			<RepoSidebar
				{workspace}
				{repoPath}
				{remoteState}
				pane={sidePanes.sidebar}
				branchesCollapsed={props.leftPaneCollapsed}
				reviewsCollapsed={props.reviewLeftPaneCollapsed}
				{panels}
				onopenmessageeditor={writeMessage}
			/>
			<RepoCenter
				{workspace}
				{remoteState}
				{mergePicks}
				{diffContext}
				{panels}
				{tabActive}
				windowFocused={props.windowFocused}
				threadFilter={props.threadFilter}
				onthreadfilterchange={props.onthreadfilterchange}
				{draftSummaryFocused}
				onopenmessageeditor={writeMessage}
				{onready}
			/>
			<RepoDetailPane
				{workspace}
				{repoPath}
				{mergePicks}
				pane={sidePanes.detailPane}
				collapsed={props.rightPaneCollapsed}
				{tabActive}
				{panels}
				{detailContext}
				onopenmessageeditor={writeMessage}
				ondraftsummaryfocuschange={(focused) => {
					draftSummaryFocused = focused;
				}}
			/>
		</div>
		{#if center.showsRebase}
			<InteractiveRebase
				bind:this={workspace.rebaseView}
				{rebase}
				{panels}
				{repoPath}
				keysActive={tabActive}
				diffOptions={workspace.diffOptions}
				detailPane={sidePanes.rebaseDetailPane}
				detailPaneCollapsed={props.rightPaneCollapsed}
				diffContext={{
					...diffContext,
					takesComments: workspace.takesComments({
						compare: false,
						reviewMode: false,
					}),
					viewComments: workspace.rebaseComments,
					composerSession: review.composerFor(rebase.composerTarget),
					composerTarget: rebase.composerTarget,
				}}
				{detailContext}
				{onready}
			/>
		{/if}
	</main>
</div>

{#if workspace.finder.shown}
	{@const { purpose, files } = workspace.finder.shown}
	<FileFinder
		{files}
		commentCounts={review.counts.byCurrentFile}
		commentTallies={review.counts.tallyByCurrentFile}
		{purpose}
		onselect={(path) => workspace.openFoundFile(path, purpose)}
		onclose={() => workspace.finder.close()}
	/>
{/if}

<MessageEditor bind:this={messageEditor} title={messageTitle} />
