<script lang="ts">
import { untrack } from "svelte";
import type { ContentMode } from "../../lib/files/diff-modes.js";
import { openFocusedFind } from "../../lib/find-scope.js";
import type { ColumnVisibility } from "../../lib/graph/column-visibility.js";
import { inertWhile } from "../../lib/inert-while.js";
import { onMenuCommand } from "../../lib/menu-command.js";
import { mergeDraftBlocker } from "../../lib/merge/merge-picks.js";
import type { MessageToEdit } from "../../lib/message-editor.js";
import {
	RepoWorkspace,
	type RepoWorkspaceView,
} from "../../lib/repo/repo-workspace.svelte.js";
import { SidePanes } from "../../lib/repo/side-panes.svelte.js";
import { badgeFor } from "../../lib/review/review-filter.js";
import type { LoadedPreference } from "../../lib/settings/loaded-preference.svelte.js";
import { clearErrorsSaying } from "../../lib/toast.svelte.js";
import FileFinder from "../files/FileFinder.svelte";
import MachineBand from "../tabs/MachineBand.svelte";
import InteractiveRebase from "./InteractiveRebase.svelte";
import MessageEditor from "./MessageEditor.svelte";
import PushRecoveryPrompt from "./PushRecoveryPrompt.svelte";
import type { CommitDetailContext, DiffContext } from "./pane-context.js";
import RepoCenter from "./RepoCenter.svelte";
import RepoDetailPane from "./RepoDetailPane.svelte";
import RepoSidebar from "./RepoSidebar.svelte";
import type { CommitDetailPanel, repoPanels } from "./repo-panels.js";

interface Props extends RepoWorkspaceView {
	panels: typeof repoPanels;
	windowFocused: boolean;
	columnVisibility: LoadedPreference<ColumnVisibility>;
	onready: () => void;
	oncontentmodechange: (mode: ContentMode) => void;
}

const props: Props = $props();
const { panels, repoPath, tab, tabActive, onready } = $derived(props);

let DetailPanel = $state.raw<CommitDetailPanel | null>(null);

// `props` stays live, so the workspace reads each prop as it is now.
const workspace = untrack(() => new RepoWorkspace(props, loadDetailPanel));
const { center, keys, review } = workspace;

let root: HTMLDivElement;
let messageEditor: MessageEditor;
let messageTitle = $state("");
let draftSummaryFocused = $state(false);

const sidePanes = untrack(
	() =>
		new SidePanes({
			view: () => {
				if (center.showsRebase) return "rebase";

				return review.open ? "review" : "main";
			},
			listsHistory: () => workspace.history.shown,
			panes: props.panes,
		}),
);

// Getters, so a view reads each of these alone. Gathered into one derived object,
// they would all count as changed when a comment arrives, and the diff would drop
// the lines selected in it.
const diffContext: DiffContext = {
	get repoPath() {
		return repoPath;
	},
	get diffPreferences() {
		return props.diffPreferences;
	},
	get contentMode() {
		return props.contentMode;
	},
	get oncontentmodechange() {
		return props.oncontentmodechange;
	},
	get reviewFilter() {
		return workspace.reviewFilter;
	},
	get activeReviewId() {
		return review.comments.activeReviewId;
	},
	get activeReview() {
		return review.comments.activeReview;
	},
	editorSessionForThread: review.diffEditor,
};
const detailContext: CommitDetailContext = {
	get repoPath() {
		return repoPath;
	},
	reviewComments: review.comments,
	get reviewFilter() {
		return workspace.reviewFilter;
	},
	get commentTallies() {
		return review.tallies.byFile;
	},
	get activeReviewId() {
		return review.comments.activeReviewId;
	},
	editorSessionForThread: review.commitNoteEditor,
	editorDraftFor: review.draftEditor,
	get treeViewEnabled() {
		return workspace.treeView;
	},
	ontreeviewtoggle: workspace.toggleTreeView,
};

onMenuCommand({ event: "search-toggle", name: "Find" }, () => {
	if (tabActive && !openFocusedFind(root)) workspace.openFind();
});
onMenuCommand({ event: "file-history-find", name: "File History" }, () => {
	void workspace.finder.open("history");
});

$effect(() => {
	if (!tabActive) return;

	return props.windowReview.follow({
		get showsPanel() {
			return center.showsReview;
		},
		showPanel: () => review.session.showPanel(),
	});
});

$effect(() => {
	const view = badgeFor(workspace.commentsInFront, workspace.reviewFilter);
	const total = badgeFor(
		review.comments.threads,
		props.windowReview.threadFilter,
	);
	tab.commentCounts = {
		view: view.count,
		total: total.count,
		viewTone: view.tone,
		totalTone: total.tone,
	};
});

$effect(() => {
	tab.shownHead = workspace.navigation.headOid;
});

$effect(() => {
	const reason = mergeDraftBlocker(
		tab.mergePicks,
		repoPath,
		"closing this repository",
	);
	if (!reason) return;

	return () => clearErrorsSaying(reason);
});

async function loadDetailPanel() {
	const panel = await panels.CommitDetail();
	DetailPanel = panel.default;
}

function writeMessage({
	title,
	message,
}: MessageToEdit): Promise<string | null> {
	messageTitle = title;
	return messageEditor.open(message);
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
		remoteState={tab.remoteState}
		changes={workspace.changes}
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
				remoteState={tab.remoteState}
				pane={sidePanes.sidebar}
				{panels}
				onopenmessageeditor={writeMessage}
			/>
			<RepoCenter
				{workspace}
				remoteState={tab.remoteState}
				mergePicks={tab.mergePicks}
				{diffContext}
				{panels}
				columnVisibility={props.columnVisibility}
				{tabActive}
				windowFocused={props.windowFocused}
				windowReview={props.windowReview}
				{draftSummaryFocused}
				onopenmessageeditor={writeMessage}
				{onready}
			/>
			<RepoDetailPane
				{workspace}
				{repoPath}
				mergePicks={tab.mergePicks}
				pane={sidePanes.detailPane}
				{tabActive}
				{panels}
				{DetailPanel}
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
				{workspace}
				{panels}
				keysActive={tabActive}
				detailPane={sidePanes.rebaseDetailPane}
				{diffContext}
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
		commentTallies={review.tallies.byCurrentFile}
		{purpose}
		onselect={(path) => workspace.openFoundFile(path, purpose)}
		onclose={() => workspace.finder.close()}
	/>
{/if}

<MessageEditor bind:this={messageEditor} title={messageTitle} />
