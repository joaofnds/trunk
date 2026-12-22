<script lang="ts">
import { listen } from "@tauri-apps/api/event";
import { onDestroy, tick, untrack } from "svelte";
import {
	type CoalescedTask,
	createCoalescedTask,
} from "../lib/coalesced-task.js";
import type { GraphResponse, Side, Thread } from "../lib/command-replies.js";
import { buildCommentCounts } from "../lib/comment-counts.js";
import { CommitFormSession } from "../lib/commit-form-session.svelte.js";
import { CommitNavigation } from "../lib/commit-navigation.svelte.js";
import { CommitSelection } from "../lib/commit-selection.svelte.js";
import { Comparison } from "../lib/comparison.svelte.js";
import type { DiffPreferences } from "../lib/diff-preferences.svelte.js";
import type { ReadingLine } from "../lib/diff-rows.js";
import { DirtyCounts } from "../lib/dirty-counts.svelte.js";
import { keepDraftsThroughUpdate } from "../lib/drafts-for-update.js";
import type { FinderPurpose } from "../lib/file-finder.js";
import { FileFinderRequest } from "../lib/file-finder-request.svelte.js";
import { GitFileHistories } from "../lib/file-history.js";
import {
	FileHistoryVisit,
	type PressTarget,
} from "../lib/file-history-visit.svelte.js";
import { FileOpening } from "../lib/file-opening.js";
import { GitFileVersions, VersionRead } from "../lib/file-version.svelte.js";
import { FindRequest } from "../lib/find-request.svelte.js";
import { openFocusedFind } from "../lib/find-scope.js";
import { inertWhile } from "../lib/inert-while.js";
import { safeInvoke } from "../lib/invoke.js";
import {
	focusInEditable,
	keyChord,
	keyInDialog,
	onMac,
} from "../lib/keyboard.js";
import { LeftHistory } from "../lib/left-history.svelte.js";
import { LiveFileDiff } from "../lib/live-file-diff.svelte.js";
import { onMenuCommand } from "../lib/menu-command.js";
import {
	createMergePicks,
	type MergePicksStore,
	mergeDraftBlocker,
} from "../lib/merge-picks.js";
import { OpenDiffs } from "../lib/open-diffs.svelte.js";
import { RebasePreview } from "../lib/rebase-preview.svelte.js";
import { RefreshSignals } from "../lib/refresh-signals.svelte.js";
import type { RemoteState } from "../lib/remote-state.svelte.js";
import { createReviewComments } from "../lib/review-comments.svelte.js";
import {
	batchCommitHashLookups,
	provideReviewCommitLinks,
} from "../lib/review-commit-links.svelte.js";
import { createReviewDraftRecovery } from "../lib/review-draft-recovery.svelte.js";
import {
	createReviewEditorStore,
	type ReviewComposerTarget,
	type ReviewEditorHost,
	type ReviewEditorStore,
} from "../lib/review-editors.svelte.js";
import { ALL_THREADS, badgeFor } from "../lib/review-filter.js";
import { ReviewJumps } from "../lib/review-jump.svelte.js";
import { createReviewSession } from "../lib/review-session.svelte.js";
import { provideSigningReviewer } from "../lib/reviewer.svelte.js";
import { sameData } from "../lib/same-data.js";
import { createSavedCommitDraft } from "../lib/saved-commit-draft.svelte.js";
import { getScheduler } from "../lib/scheduler.js";
import type { ShownFile } from "../lib/shown-file.js";
import {
	createSidePanes,
	reportPaneLayoutUnsaved,
} from "../lib/side-panes.svelte.js";
import { StagingSelection } from "../lib/staging-selection.svelte.js";
import {
	changeTreeViewEnabled,
	setLeftPaneWidth,
	setRightPaneWidth,
	treeViewPreference,
} from "../lib/store.js";
import { diffTakesComments } from "../lib/takes-comments.js";
import { clearErrorsSaying, showToast } from "../lib/toast.svelte.js";
import type {
	ContentMode,
	DiffRequestOptions,
	ReviewFilter,
	ReviewTone,
	ThreadFilter,
} from "../lib/types.js";
import Splitter from "../lib/ui/Splitter.svelte";
import { isUpdateFrozen } from "../lib/updates-lifecycle.js";
import type { UncommittedCounts } from "../lib/wip-row.js";
import {
	altersOpenFiles,
	type CurrentFile,
	readCurrentFile,
	readStagingFileDiff,
	type StagingFile,
} from "../lib/working-tree-file.js";
import BranchSidebar from "./BranchSidebar.svelte";
import CommitGraph from "./CommitGraph.svelte";
import CommitPane from "./CommitPane.svelte";
import FileFinder from "./FileFinder.svelte";
import FileHistoryPanel from "./FileHistoryPanel.svelte";
import InteractiveRebase from "./InteractiveRebase.svelte";
import LazyView from "./LazyView.svelte";
import MachineBand from "./MachineBand.svelte";
import MergeDraftRecovery from "./MergeDraftRecovery.svelte";
import MessageEditor from "./MessageEditor.svelte";
import PushRecoveryPrompt from "./PushRecoveryPrompt.svelte";
import { repoPanels } from "./repo-panels.js";
import StagingPanel from "./StagingPanel.svelte";
import VersionCommit from "./VersionCommit.svelte";

interface Props {
	panels?: typeof repoPanels;
	onready?: () => void;
	onrecoveryready?: (error: string | null) => void;
	ondirtychange?: (counts: UncommittedCounts) => void;
	repoPath: string;
	mergePicks?: MergePicksStore;
	remoteState: RemoteState;
	leftPaneWidth: number;
	leftPaneCollapsed: boolean;
	reviewLeftPaneCollapsed?: boolean;
	rightPaneWidth: number;
	rightPaneCollapsed: boolean;
	// Whether this is the active tab. Visited tabs stay mounted, so window-global
	// menu events (search-toggle) need it to tell themselves apart.
	tabActive: boolean;
	// Whether the window has focus, so the review panel can tell the user is
	// looking at the replies it shows. Required, so a mount that forgets it
	// fails the type check instead of never marking a reply seen.
	windowFocused: boolean;
	// Whether the window is in review mode. A tab joins when it becomes active.
	reviewActive: boolean;
	// Hides review threads from the graph and the diff. Owned by App.
	reviewThreadsHidden?: boolean;
	// The global thread filter, owned by App. The review panel always shows
	// what it picks, and the graph and the diff do unless threads are hidden.
	threadFilter?: ThreadFilter;
	// Asks App to change the panel's filter, from its presets and state counts.
	onthreadfilterchange?: (filter: ThreadFilter) => void;
	contentMode: ContentMode;
	oncontentmodechange: (mode: ContentMode) => void;
	diffPreferences: DiffPreferences;
	// Tells App whether the center shows the review panel or a diff over it, so
	// the toolbar's Review button lights only for the panel and otherwise
	// returns to it.
	onreviewpanelshowingchange: (showing: boolean) => void;
	// Tells App what the toolbar's badges count: the comments on the view in
	// front, and every comment of the active review.
	oncommentcountschange?: (counts: {
		view: number;
		total: number;
		viewTone: ReviewTone | null;
		totalTone: ReviewTone | null;
	}) => void;
	// The commit the graph shows as HEAD, or null before it shows one. The
	// toolbar aims Undo at it, so Undo takes back the commit the user sees.
	onshownheadchange?: (oid: string | null) => void;
	onleftpanecollapsedchange: (collapsed: boolean) => void;
	onrightpanecollapsedchange: (collapsed: boolean) => void;
	onleftpanewidthchange: (width: number) => void;
	onrightpanewidthchange: (width: number) => void;
	// Review mode hides the graph, so showing a commit there means leaving it.
	onleavereview: () => void;
}

let {
	panels = repoPanels,
	repoPath,
	mergePicks = createMergePicks(),
	remoteState,
	leftPaneWidth,
	leftPaneCollapsed,
	reviewLeftPaneCollapsed = leftPaneCollapsed,
	rightPaneWidth,
	rightPaneCollapsed,
	tabActive,
	windowFocused,
	reviewActive,
	reviewThreadsHidden = false,
	threadFilter = ALL_THREADS,
	onthreadfilterchange,
	contentMode,
	oncontentmodechange,
	diffPreferences,
	onreviewpanelshowingchange,
	oncommentcountschange,
	onshownheadchange,
	onleftpanecollapsedchange,
	onrightpanecollapsedchange,
	onleftpanewidthchange,
	onrightpanewidthchange,
	onleavereview,
	onready,
	onrecoveryready,
	ondirtychange,
}: Props = $props();

// What the graph and the diff show: nothing while review threads are hidden.
const reviewFilter = $derived<ReviewFilter>(
	reviewThreadsHidden ? "none" : threadFilter,
);

const scheduler = getScheduler();
let repoViewActive = true;
const activeRepository = () => (repoViewActive ? repoPath : null);

// The rendered-markdown view refetches off this token rather than through the
// selected-diff task, so it needs its own coalesced task to stay behind the
// same path gate as the rest of the open file's work.
const displayedDiffNotification = createCoalescedTask(scheduler, async () => {
	diffRefreshToken += 1;
});

const reviewSession = createReviewSession();

// Every view of the tab reads its comments here, so one change reaches them all.
const reviewComments = createReviewComments(
	untrack(() => repoPath),
	scheduler,
);
$effect(() => reviewComments.setActive(tabActive));
const reviewEditors: ReviewEditorStore = createReviewEditorStore();

provideSigningReviewer(untrack(() => repoPath));
onDestroy(() => reviewComments.destroy());

const editorSessionFor = (host: ReviewEditorHost) => (thread: Thread) =>
	reviewEditors.thread(thread.review_id, host, thread.id);
const editorSessionForPanelThread = editorSessionFor("review-panel");
const editorSessionForCommitNoteThread = editorSessionFor("commit-notes");
const editorSessionForDiffThread = editorSessionFor("diff");
const editorDraftFor = (
	reviewId: string | null,
	surface: string,
	target: string,
) => reviewEditors.draft(reviewId, surface, target);
const editorNoteSessionFor = (reviewId: string | null, surface: string) =>
	reviewEditors.note(reviewId, surface);

$effect(() => {
	// A tab switch hides its review. Ending review closes it in every tab.
	const active = reviewActive;
	if (active && !tabActive) return;

	untrack(() => {
		if (reviewSession.state.reviewActive !== active)
			reviewSession.setReviewActive(active);
	});
});

// Reconcile repository-tab editor state against the authoritative active-review
// snapshot. Filtered or hidden projections must never decide whether a thread or
// reply is still alive, because doing so would erase an editor merely by changing
// views. Inactive-review sessions remain available for the next review switch.
$effect(() => {
	void reviewComments.revision;
	reviewEditors.reconcile({
		reviewId: reviewComments.activeReviewId,
		threads: reviewComments.threads,
		authoritative: reviewComments.threadsAuthoritative,
	});
});

$effect(() => {
	if (tabActive && reviewMode) onreviewpanelshowingchange(reviewPanelShown);
});

// The Toolbar Review button, clicked while the center pane shows a diff, asks to
// return to the review panel (rather than ending the session). The event is
// window-global like review-toggle; only the active review tab responds.
$effect(() => {
	let unlisten: (() => void) | undefined;
	listen<void>("review-show-panel", () => {
		if (isUpdateFrozen()) return;
		if (tabActive && reviewMode) reviewSession.showPanel();
	}).then((fn) => {
		unlisten = fn;
	});
	return () => unlisten?.();
});

let diffPanelRef = $state<{
	openFind(): void;
	readingLine(): ReadingLine | null;
	jumpToThread: (
		thread: Thread,
		startLine: number,
		endLine: number,
		side: Side,
	) => void;
} | null>(null);

const signals = new RefreshSignals({
	scheduler,
	repository: () => repoPath,
	active: () => tabActive,
	onrefresh: () => fileHistory.localWorkChanged(),
	onserverreplaced: () => commitGraphRef?.forgetRevision(),
	readsAfter: (paths) => [
		dirtyCounts.refresh,
		...(altersOpenFiles(paths, openFilePaths()) ? openFileReads() : []),
	],
});
const dirtyCounts = new DirtyCounts({
	scheduler,
	repository: activeRepository,
	onchange: (counts) => ondirtychange?.(counts),
});
const resolveReviewHashes = $derived.by(() => {
	// A fetch or history change can make a previously missing hash available.
	void signals.repository;
	void signals.graphRevision;
	const path = repoPath;
	return batchCommitHashLookups((hashes) =>
		safeInvoke("resolve_commit_hashes", {
			path,
			hashes,
		}),
	);
});
provideReviewCommitLinks({
	resolve: (hashes) => resolveReviewHashes(hashes),
	navigate(oid) {
		if (!tabActive) return;
		if (showRebaseEditor) void rebase.focus(oid);
		else if (reviewMode) void reviewJumps.toCommit(oid);
		else void navigation.goTo(oid);
	},
});
let headBranch = $state<string | undefined>(undefined);
const commitFormSession = new CommitFormSession();
let draftSummaryFocused = $state(false);
const savedDraft = createSavedCommitDraft({
	repository: () => repoPath,
	form: commitFormSession,
});
const treeViewEnabled = $derived($treeViewPreference.value);

// The file open from the staging panel. The merge editor reads a conflicted one.
const stagingDiff = new LiveFileDiff<StagingFile>({
	scheduler,
	repository: activeRepository,
	options: buildDiffOptions,
	read: readStagingFileDiff,
	reads: (file) => file.kind !== "conflicted",
	couldNotOpen: () => "Failed to load diff",
	keepsLinesOnFailure: true,
});
const selectedFile = $derived(stagingDiff.selected);
// Bumped on every coalesced repo-changed notification so the rendered-markdown preview
// refetches alongside Source's fileDiffs (the fs watcher only reaches Source's
// data path; the preview holds its own fetch).
let diffRefreshToken = $state(0);
let stagingPanelRef = $state<StagingPanel | null>(null);

const finder = new FileFinderRequest({
	repository: activeRepository,
	available: (purpose) =>
		purpose === "history" ? historyFinderAvailable : finderAvailable,
	review: () =>
		reviewComments.revision === 0
			? null
			: {
					activeReviewId: reviewComments.activeReviewId,
					shownReviewId: reviewComments.shownReviewId,
				},
});

// The file the finder opened. It carries no view oid, so no comment renders
// against it. One that has gone, or has stopped being readable,
// drops its lines, which stops the user selecting lines no longer in the file.
const currentFileDiff = new LiveFileDiff<CurrentFile>({
	scheduler,
	repository: activeRepository,
	options: buildDiffOptions,
	read: readCurrentFile,
	reads: () => true,
	couldNotOpen: ({ path }) => `Could not open ${path}`,
	keepsLinesOnFailure: false,
});
const selectedCurrentFile = $derived(currentFileDiff.selected?.path ?? null);

function openFoundFile(path: string, purpose: FinderPurpose) {
	if (purpose === "history")
		pressFileHistory({ side: { type: "workingTree" }, path });
	void files.current(path);
}

// A file's history through its renames, and the version of the file the reader
// stepped to in it, which takes the center over the diff they came from.
const fileHistory = $derived(
	new FileHistoryVisit({
		histories: new GitFileHistories(repoPath),
		diff: () => diffs.name,
	}),
);
const fileVersions = $derived(new GitFileVersions(repoPath));
const versionShown = $derived(fileHistory.version !== null);
// The version on show and its commit, which the commit pane shows beside it.
const versionRead = $derived(new VersionRead({ versions: fileVersions }));
// A version opens its commit in the detail pane, as choosing a commit does.
$effect(() => {
	if (!versionShown) return;

	untrack(() => {
		if (rightPaneCollapsed && !reviewMode) onrightpanecollapsedchange(false);
	});
});
let fileVersionView = $state<{
	openFind(): void;
	readingLine(): ReadingLine | null;
} | null>(null);

function pressHistory(target: PressTarget) {
	void fileHistory.press(target);
}

function pressFileHistory(shown: ShownFile) {
	pressHistory({ kind: "file", shown });
}

// The toolbar's history of the file a diff shows, closed by a second press.
function toggleShownFileHistory(shown: ShownFile) {
	if (fileHistory.presses({ kind: "file", shown })) fileHistory.close();
	else pressFileHistory(shown);
}

const leftHistory = new LeftHistory({
	history: () => fileHistory,
	diff: () => diffs.name,
	versionLine: () => fileVersionView?.readingLine() ?? null,
	diffLine: () => diffPanelRef?.readingLine() ?? null,
});

function showVersionInGraph(commit: string) {
	const diff = diffs.shown;
	leftHistory.leave(() =>
		diff === null ? Promise.resolve() : files.again(diff),
	);
	handleDiffClose();
	if (reviewMode) void reviewJumps.toCommit(commit);
	else void navigation.goTo(commit);
}

const commitSelection = new CommitSelection({
	scheduler,
	repository: activeRepository,
	options: buildDiffOptions,
	treeView: () => treeViewEnabled,
	loadDetailPanel: () => panels.CommitDetail(),
	onland: () => stagingDiff.close(),
	onopenfile: (path) => {
		currentFileDiff.close();
		// Close the review panel (swap to diff) so the clicked file is visible.
		if (reviewSession.state.reviewActive && selectedCommitFile !== path)
			reviewSession.showDiff();
	},
});
const selectedCommitOid = $derived(commitSelection.oid);
const requestedCommitOid = $derived(commitSelection.requestedOid);
const historyDetails = commitSelection.details;
const commitDetail = $derived(historyDetails.detail);
const commitDiff = commitSelection.diff;
const selectedCommitFile = $derived(commitDiff.path);

// Dismiss a blocked close's warning when it no longer lists the current drafts.
$effect(() => {
	const reason = mergeDraftBlocker(
		mergePicks,
		repoPath,
		"closing this repository",
	);
	if (reason) return () => clearErrorsSaying(reason);
});

const comparison = new Comparison(activeRepository, buildDiffOptions);
const requestedCompare = $derived(comparison.requested);
const navigation = new CommitNavigation({
	commit: commitSelection,
	comparison,
	repository: activeRepository,
	options: buildDiffOptions,
	graph: () => commitGraphRef,
	onselect: () => {
		// Review mode has no detail pane to open, and its panel makes way for the
		// commit pressed.
		if (reviewMode) reviewSession.showDiff();
		else openDetailPane();
	},
	oncompare: openDetailPane,
});
const staging = new StagingSelection({
	diff: stagingDiff,
	mergePicks: untrack(() => mergePicks),
	repository: activeRepository,
	treeView: () => treeViewEnabled,
	list: () => stagingPanelRef,
	recount: () => dirtyCounts.refresh.run(),
	onopen: () => {
		navigation.cancelPress();
		// The review panel covers even the file already open.
		if (reviewMode) reviewSession.showDiff();
	},
	onaction: () => fileHistory.localWorkChanged(),
	onreload: () => {
		diffRefreshToken += 1;
	},
	inFront: () => {
		const unmoved = navigation.intent();

		return () =>
			unmoved() && tabActive && !showRebaseEditor && !reviewPanelShown;
	},
});

const files = new FileOpening({
	navigation,
	commit: commitSelection,
	comparison,
	staging,
	stagingDiff,
	current: currentFileDiff,
	session: reviewSession,
	onopencurrent: () => finder.close(),
});

function openDetailPane() {
	if (rightPaneCollapsed) onrightpanecollapsedchange(false);
}

let commitGraphRef = $state<{
	openFind(): void;
	scrollToOid: (oid: string, isStillRequested?: () => boolean) => Promise<void>;
	showGraph: (graph: GraphResponse) => void;
	loadedRows: () => number;
	forgetRevision: () => void;
} | null>(null);

// The graph loads its first page once the stored visibility of refs is read, so
// it never paints a hidden ref first.
let refVisibilityResolved = $state(false);
const rebase = new RebasePreview({
	repository: activeRepository,
	options: buildDiffOptions,
	onopen: () => fileHistory.close(),
	onrewritten: () => {
		stagingDiff.close();
		navigation.clear();
	},
});
const showRebaseEditor = $derived(rebase.previewed !== null);
let repoRoot: HTMLDivElement;
let rebaseView = $state<InteractiveRebase | null>(null);

const diffs = new OpenDiffs({
	comparison,
	commit: commitSelection,
	staging: stagingDiff,
	current: currentFileDiff,
	contentMode: () => contentMode,
	options: buildDiffOptions,
});

const reviewJumps = new ReviewJumps({
	navigation,
	commit: commitSelection,
	session: reviewSession,
	openCurrentFile: files.current,
	openPath: () => (diffs.open ? diffs.path : null),
	diff: () => diffPanelRef,
	reviewShown: (thread) =>
		reviewActive &&
		reviewMode &&
		reviewComments.shownReviewId === thread.review_id,
	leaveReview: () => onleavereview(),
});

// Review mode holds the window: the reviews in the left pane, the shown review
// or one of its diffs in the center, and no right pane.
const reviewMode = $derived(reviewSession.state.reviewActive);
const sidePanes = createSidePanes({
	view: () => {
		if (showRebaseEditor) return "rebase";
		return reviewMode ? "review" : "main";
	},
	listsHistory: () => historyListed,
	sidebar: {
		width: () => leftPaneWidth,
		collapsed: () => (reviewMode ? reviewLeftPaneCollapsed : leftPaneCollapsed),
		onwidthchange: (width) => onleftpanewidthchange(width),
		oncollapsedchange: (collapsed) => onleftpanecollapsedchange(collapsed),
		store: (width) =>
			void setLeftPaneWidth(width).catch(reportPaneLayoutUnsaved),
	},
	detailPane: {
		width: () => rightPaneWidth,
		collapsed: () => rightPaneCollapsed,
		onwidthchange: (width) => onrightpanewidthchange(width),
		oncollapsedchange: (collapsed) => onrightpanecollapsedchange(collapsed),
		store: (width) =>
			void setRightPaneWidth(width).catch(reportPaneLayoutUnsaved),
	},
});
let reviewListPane = $state<HTMLDivElement | null>(null);

// The review panel claims the center pane until a selection swaps it for the diff.
const reviewPanelShown = $derived(
	reviewMode && !(reviewSession.state.rightPaneMode === "diff" && diffs.open),
);
const reviewPanelVisible = $derived(
	tabActive && reviewPanelShown && !showRebaseEditor,
);
const finderAvailable = $derived(
	tabActive && reviewActive && reviewPanelShown && !showRebaseEditor,
);
const historyFinderAvailable = $derived(tabActive && !showRebaseEditor);

let showMergeEditor = $derived(selectedFile?.kind === "conflicted");
// The graph stays mounted under whatever covers the center pane, as a background
// tab stays mounted under the active one, so closing a diff returns to the rows
// and scroll position the user left rather than to the top of a fresh first page.
const graphCovered = $derived(
	reviewPanelShown || diffs.open || showRebaseEditor || versionShown,
);

// A file's history takes the sidebar's place, so the code and the commit or
// draft beside it stay as the reader left them.
const historyListed = $derived(fileHistory.shown);

// The view the Find command searches, named apart from its component so a Find
// pressed while that component's code still loads can wait for it.
type FindRoute = "graph" | "rebase-diff" | "rebase-plan" | "version" | "diff";
const findRoute = $derived<FindRoute | null>(
	!graphCovered
		? "graph"
		: versionShown
			? "version"
			: showRebaseEditor
				? rebase.diff.path
					? "rebase-diff"
					: "rebase-plan"
				: reviewPanelShown
					? null
					: "diff",
);
const find = new FindRequest<FindRoute>({
	shown: () => findRoute,
	active: () => tabActive,
	searchable: (route) => {
		if (route === "graph") return commitGraphRef;
		if (route === "version") return fileVersionView;
		if (route === "diff") return diffPanelRef;

		return rebaseView?.findTarget() ?? null;
	},
});
onMenuCommand("search-toggle", "Find", () => {
	if (tabActive && !openFocusedFind(repoRoot)) find.open();
});
onMenuCommand("file-history-find", "File History", () => {
	void finder.open("history");
});

// The pick of a shown review outlives review mode, so reading
// reviewComments.diffThreads outside it would hide the active review's
// threads, and every new comment, from each ordinary diff.
let diffThreads = $derived(
	reviewMode ? reviewComments.diffThreads : reviewComments.threads,
);

const viewComments = $derived(
	diffs.commentsIn(diffThreads, reviewComments.snapshots),
);
const rebaseViewComments = $derived(
	rebase.commentsIn(reviewComments.threads, reviewComments.snapshots),
);
const composerFor = (target: ReviewComposerTarget) =>
	reviewEditors.composer(target, reviewComments.activeReviewId);

// Every badge counts the filtered threads. The review panel holds them all, so
// a filter never hides one from what ends, copies or lists the review.
let presentation = $derived(
	buildCommentCounts(
		reviewComments.threads,
		reviewComments.snapshots,
		reviewFilter,
	),
);

// The comments on the whole commit, which its details show.
const notesOn = (oid: string) =>
	reviewComments.threads.filter(
		(thread) => thread.anchor === null && thread.commit_oid === oid,
	);

// What every diff in the window takes from it, whichever file it shows.
const diffContext = $derived({
	repoPath,
	diffPreferences,
	contentMode,
	oncontentmodechange,
	reviewFilter,
	activeReviewId: reviewComments.activeReviewId,
	activeReview: reviewComments.activeReview,
	editorSessionForThread: editorSessionForDiffThread,
});
// What the details of every commit in the window take from it.
const detailContext = $derived({
	repoPath,
	reviewComments,
	reviewFilter,
	commentCounts: presentation.byFile,
	commentTallies: presentation.tallyByFile,
	activeReviewId: reviewComments.activeReviewId,
	editorSessionForThread: editorSessionForCommitNoteThread,
	editorDraftFor,
	treeViewEnabled,
	ontreeviewtoggle: handleTreeViewToggle,
});

// Only the comments governed by the current pane receive the small toolbar
// badge. The same thread set feeds both its count and its tone.
let currentViewComments = $derived.by<Thread[]>(() => {
	if (requestedCompare) return [];
	if (showRebaseEditor) {
		if (rebase.diff.path) return rebaseViewComments;
		return rebase.shownDetail ? notesOn(rebase.shownDetail.oid) : [];
	}
	if (diffs.path !== null) return viewComments;
	if (selectedCommitOid && commitDetail) return notesOn(commitDetail.oid);
	return [];
});

const viewBadge = $derived(badgeFor(currentViewComments, reviewFilter));

// Every thread in the active review, for the Review button badge: independent
// of which pane the user is looking at and of hiding review threads, like the
// panel it opens.
const reviewBadge = $derived(badgeFor(reviewComments.threads, threadFilter));

// App copies the map it writes these counts to, so an effect that tracked the
// callback would run on the state it changes, without end.
$effect(() => {
	const counts = {
		view: viewBadge.count,
		total: reviewBadge.count,
		viewTone: viewBadge.tone,
		totalTone: reviewBadge.tone,
	};
	untrack(() => oncommentcountschange?.(counts));
});

$effect(() => {
	const oid = navigation.headOid;
	untrack(() => onshownheadchange?.(oid));
});

onDestroy(() => {
	repoViewActive = false;
	signals.dispose();
	displayedDiffNotification.dispose();
	dirtyCounts.refresh.dispose();
	stagingDiff.dispose();
	currentFileDiff.dispose();
});

function buildDiffOptions(): DiffRequestOptions {
	return diffPreferences.requestOptions(contentMode);
}

/** The working-tree paths whose content the open views are showing. */
function openFilePaths(): string[] {
	const staging =
		selectedFile?.kind === "conflicted" ? null : (selectedFile?.path ?? null);

	return [staging, selectedCurrentFile].filter((path) => path !== null);
}

function openFileReads(): CoalescedTask[] {
	return [
		displayedDiffNotification,
		stagingDiff.readAfterChange(),
		currentFileDiff.readAfterChange(),
	].filter((read) => read !== null);
}

/** WIP row clicked -- switch to staging view and auto-open right pane if collapsed. */
function handleWipClick() {
	if (requestedCompare !== null) comparison.close();
	navigation.clear();
	openDetailPane();
}

async function focusDraftSummary() {
	handleWipClick();
	await tick();
	await stagingPanelRef?.focusDraftSummary();
}

/** The reader closes the diff, and the history read from it closes with it. */
function closeDiff() {
	handleDiffClose();
	fileHistory.close();
}

function handleDiffClose() {
	navigation.cancelPress();

	diffs.close();
}

function handleTreeViewToggle() {
	void changeTreeViewEnabled(!treeViewEnabled).catch(() => {
		showToast("Could not save the file view setting", "error");
	});
}

const reviewDraft = createReviewDraftRecovery({
	repository: activeRepository,
	comments: reviewComments,
	editors: reviewEditors,
	open: files.commented,
	shows: (target, reviewId) =>
		composerFor(diffs.composerTarget) ===
			reviewEditors.composer(target, reviewId) &&
		diffs.open &&
		!diffs.error,
});

void Promise.all([savedDraft.restored, reviewDraft.finished]).then(() => {
	if (repoViewActive) onrecoveryready?.(savedDraft.error ?? reviewDraft.error);
});

keepDraftsThroughUpdate({
	repository: () => repoPath,
	form: commitFormSession,
	editors: reviewEditors,
	mergePicks: () => mergePicks,
	savedCommit: savedDraft,
	savedComment: reviewDraft,
});

/** What an Escape closes, the topmost thing over the graph first. */
function closedByEscape(): (() => void) | null {
	// A file's history, and a version of the file it lays over the code, end
	// in one step on the code the reader opened the history from.
	if (historyListed || versionShown) return () => fileHistory.close();
	// The diff or merge editor under the review panel is the one ending the
	// review returns to, so an Escape on the panel leaves it.
	if (reviewPanelShown) return null;
	// The plan the rebase editor holds is lost when it closes, so Escape only
	// closes the diff open over it.
	if (showRebaseEditor)
		return rebase.diff.path === null ? null : () => rebase.diff.close();
	if (diffs.open) return closeDiff;
	if (requestedCompare !== null) return () => navigation.closeComparison();

	return requestedCommitOid === null ? null : () => navigation.clear();
}

function handleKeydown(e: KeyboardEvent) {
	// Visited tabs stay mounted, so the window's keys reach the hidden ones too.
	if (!tabActive || isUpdateFrozen()) return;
	// The diff's own Escape, which clears a line selection, has already run, and
	// a key typed into a field, the merge output included, is the field's.
	if (e.defaultPrevented || keyInDialog(e)) return;
	if (focusInEditable(document.activeElement)) return;

	const run = e.key === "Escape" ? closedByEscape() : historyKey(keyChord(e));
	if (run === null) return;

	e.preventDefault();
	run();
}

/** What a key that moves between a file's versions does, wherever the focus is,
 *  so a click into the code leaves the keys working. */
function historyKey(chord: string): (() => void) | null {
	if (showRebaseEditor) return null;
	if (chord === (onMac() ? "Meta+[" : "Alt+ArrowLeft"))
		return leftHistory.canGoBack ? () => leftHistory.goBack() : null;
	if (!historyListed) return null;
	if (chord === "Ctrl+n") return () => void fileHistory.older();
	if (chord === "Ctrl+p") return () => void fileHistory.newer();

	return null;
}

const MOUSE_BACK = 3;
function handleMouseup(e: MouseEvent) {
	if (e.button !== MOUSE_BACK || !tabActive || isUpdateFrozen()) return;
	if (showRebaseEditor || keyInDialog() || !leftHistory.canGoBack) return;

	e.preventDefault();
	leftHistory.goBack();
}

let messageEditorRef = $state<MessageEditor | null>(null);
let editorTitle = $state("Merge commit message");
async function handleOpenMessageEditor(
	defaultValue: string,
	title: string,
): Promise<string | null> {
	editorTitle = title;
	return (await messageEditorRef?.open(defaultValue)) ?? null;
}

// The content mode and the diff settings are shared by every tab, so a change
// made in any tab reloads the diff each mounted tab shows, hidden ones too.
let observedOptions = untrack(buildDiffOptions);
$effect(() => {
	const options = buildDiffOptions();
	if (sameData(options, observedOptions)) return;
	observedOptions = options;
	diffs.reloadAll(options);
	if (rebase.diff.path) void rebase.diff.reload(rebase.diff.path, options);
});
</script>

<svelte:window onkeydown={handleKeydown} onmouseup={handleMouseup} />

<div
	class="flex-1 overflow-hidden flex flex-col"
	bind:this={repoRoot}
	{@attach inertWhile(!tabActive)}
>
	<MachineBand {repoPath} />
	<PushRecoveryPrompt
		{repoPath}
		{remoteState}
		refreshSignal={signals.repository}
	/>
	<main
		class="flex-1 overflow-hidden flex relative"
		{@attach sidePanes.observeRow}
	>
		<!-- The graph and the panes stay mounted under the rebase editor, so leaving it
		     returns to the rows, scroll position and selection the user left. -->
		<div
			class="flex flex-1 overflow-hidden"
			class:invisible={showRebaseEditor}
			{@attach inertWhile(showRebaseEditor)}
		>
			<!-- Review mode puts the reviews where the branches were, and a file's
			     history goes where either was. The sidebar stays mounted under them,
			     since the graph's first page waits on its read, and the reviews stay
			     mounted under the history, so closing it returns to both as they were. -->
			<div
				class="shrink-0 overflow-hidden grid"
				style:width="{sidePanes.sidebar.width}px"
				hidden={reviewMode || historyListed}
				{@attach inertWhile(leftPaneCollapsed)}
			>
				<BranchSidebar
					{remoteState}
					onrefschange={(refs) => {
						headBranch = refs.local.find((branch) => branch.is_head)?.name;
					}}
					{repoPath}
					onrefreshed={() => signals.refreshAll()}
					onvisibilitychanged={(graph) => commitGraphRef?.showGraph(graph)}
					onvisibilityresolved={() => {
						refVisibilityResolved = true;
					}}
					repoListenerSettled={signals.listening}
					loadedRows={() => commitGraphRef?.loadedRows() ?? 0}
					onrefnavigate={(name) => navigation.goToRef(name)}
					refreshSignal={signals.sidebar}
					refreshImmediately={signals.immediately}
					workingTreeDirty={dirtyCounts.total > 0}
					onopenrebaseeditor={(target) => rebase.open(target)}
					onopenmessageeditor={handleOpenMessageEditor}
				/>
			</div>
			{#if reviewMode && !reviewLeftPaneCollapsed}
				<div
					class="shrink-0 overflow-hidden flex flex-col"
					style:width="{sidePanes.sidebar.width}px"
					hidden={historyListed}
					bind:this={reviewListPane}
				>
					<LazyView load={panels.ReviewList} label="reviews">
						{#snippet children(ReviewList)}
							<ReviewList {repoPath} {reviewComments} />
						{/snippet}
					</LazyView>
				</div>
			{/if}
			{#if historyListed}
				<div
					class="shrink-0 overflow-hidden flex flex-col"
					style:width="{sidePanes.sidebar.width}px"
				>
					<FileHistoryPanel
						visit={fileHistory}
						uncommittedLabel={diffs.uncommittedLabel}
						onshowcommit={showVersionInGraph}
					/>
				</div>
			{/if}
			<Splitter
				variant="pane"
				aria-label="Resize sidebar"
				value={sidePanes.sidebar.width}
				min={0}
				max={sidePanes.sidebar.max}
				onstep={sidePanes.sidebar.step}
				ontoggle={sidePanes.sidebar.toggle}
				onmousedown={sidePanes.sidebar.startResize}
			/>
			<!-- The code and, where the pane beside it has no room, the file's history
			     under it. A version of the file the reader stepped to in that history
			     covers the code, which stays mounted under it, hidden and inert, so
			     Back to diff returns to the file, scroll and selection the reader left. -->
			<div class="flex-1 overflow-hidden flex flex-col">
				<div class="flex-1 min-h-0 overflow-hidden relative">
					<div
						class="absolute inset-0"
						class:invisible={versionShown}
						{@attach inertWhile(versionShown)}
					>
						{#if reviewMode}
							<!-- The panel stays mounted, hidden, while a diff opened from it shows, so
							     closing that diff returns to the thread the reader left. -->
							<div
								class="flex flex-col h-full min-h-0 overflow-hidden"
								hidden={!reviewPanelShown}
							>
								<LazyView
									{onready}
									active={reviewPanelVisible}
									load={panels.ReviewPanel}
									label="review"
								>
									{#snippet children(ReviewPanel)}
										<ReviewPanel
											{repoPath}
											session={reviewSession}
											{reviewComments}
											{threadFilter}
											{onthreadfilterchange}
											editorSessionForThread={editorSessionForPanelThread}
											{editorNoteSessionFor}
											onJump={(thread) => reviewJumps.toThread(thread)}
											onJumpToCommit={(oid) => reviewJumps.toCommit(oid)}
											oncommentonfile={() => void finder.open("comment")}
											onopenfile={files.current}
											headBranch={headBranch ?? null}
											{tabActive}
											shown={reviewPanelShown}
											keysActive={reviewPanelVisible && !versionShown}
											{windowFocused}
											reviewList={reviewListPane}
										/>
									{/snippet}
								</LazyView>
							</div>
						{/if}
						{#if showMergeEditor && selectedFile}
							{@const conflictedFile = selectedFile}
							<!-- Kept mounted under the review panel like the diff below, so the
							     sides taken and the text typed survive the review. -->
							<div
								class="absolute inset-0"
								class:invisible={reviewPanelShown}
								{@attach inertWhile(reviewPanelShown)}
							>
								<LazyView
									active={!reviewPanelShown}
									{onready}
									load={panels.MergeEditor}
									label="merge editor"
								>
									{#snippet children(MergeEditor)}
										<MergeEditor
											{diffPreferences}
											keysActive={tabActive &&
												!showRebaseEditor &&
												!reviewPanelShown &&
												!versionShown}
											{repoPath}
											filePath={conflictedFile.path}
											unlistedDraft={staging.unlistedDrafts.includes(
												conflictedFile.path,
											)}
											onclose={closeDiff}
											onresolved={() => staging.advanceFromResolved()}
											picks={mergePicks}
										/>
									{/snippet}
								</LazyView>
							</div>
						{:else if diffs.open}
							<!-- The diff stays mounted under the review panel, hidden and inert, so
							     ending the review returns to the line the reader left. -->
							<div
								class="absolute inset-0"
								class:invisible={reviewPanelShown}
								{@attach inertWhile(reviewPanelShown)}
							>
								<LazyView
									{onready}
									active={!reviewPanelShown}
									load={panels.DiffPanel}
									label="diff"
								>
									{#snippet children(DiffPanel)}
										<DiffPanel
											bind:this={diffPanelRef}
											{...diffContext}
											keysActive={tabActive &&
												!showRebaseEditor &&
												!reviewPanelShown &&
												!versionShown}
											fileDiffs={diffs.files}
											commitDetail={diffs.commitDetail}
											compareBaseOid={diffs.compareBaseOid}
											selectedPath={diffs.path}
											diffKind={diffs.kind}
											composerSession={composerFor(diffs.composerTarget)}
											composerTarget={diffs.composerTarget}
											emptyCommit={commitSelection.empty}
											takesComments={diffTakesComments({
												compare: diffs.compared,
												reviewMode,
												threadsHidden: reviewThreadsHidden,
											})}
											{viewComments}
											refreshToken={diffRefreshToken}
											loading={diffs.loading}
											payloadStale={diffs.payloadStale}
											superseded={diffs.superseded}
											loadError={diffs.error}
											onloadfullfile={(path) => diffs.fullFile(path)}
											onretry={() => void diffs.retry()}
											onstagingaction={(path, side) =>
												staging.beginAction(path, side)}
											onclose={reviewSession.state.reviewActive
												? () => {
														closeDiff();
														reviewSession.showPanel();
													}
												: closeDiff}
											backLabel={reviewMode ? "Review" : null}
											openAt={leftHistory.diffLine}
											onopencredit={(author, shown) =>
												void fileHistory.showLastChange(author, shown)}
											onopenbefore={(author, shown) =>
												void fileHistory.showBeforeChange(author, shown)}
											onfilehistory={toggleShownFileHistory}
											fileHistoryOpen={(shown) =>
												fileHistory.presses({ kind: "file", shown })}
											onlinehistory={pressHistory}
											headCommit={navigation.headOid}
										/>
									{/snippet}
								</LazyView>
							</div>
						{/if}
						<div
							class="absolute inset-0"
							class:invisible={graphCovered}
							{@attach inertWhile(graphCovered)}
						>
							<CommitGraph
								{onready}
								{remoteState}
								bind:this={commitGraphRef}
								{repoPath}
								{headBranch}
								oncommitselect={(oid, modifiers) =>
									navigation.click(oid, modifiers)}
								oncomparecommits={(base, target) =>
									navigation.compareCommits(base, target)}
								oncommitnavigate={(oid) => navigation.select(oid)}
								snapshotNavigationIntent={() => navigation.intent()}
								oncommitschange={(rows, hasMore) =>
									navigation.showRows(rows, hasMore)}
								wipCount={dirtyCounts.total}
								wipMessage={commitFormSession.draftSubject.trim()}
								wipStats={dirtyCounts.byChange}
								onWipClick={handleWipClick}
								onFocusDraftSummary={focusDraftSummary}
								{draftSummaryFocused}
								refreshSignal={signals.graph}
								consumedRefreshSignal={signals.consumedGraph}
								onrefreshconsumed={(signal) => signals.consumeGraph(signal)}
								wipRefreshSignal={signals.worktree}
								cachedGraphRevision={signals.graphRevision}
								refreshImmediately={signals.immediately}
								{selectedCommitOid}
								navigationCommitOid={requestedCommitOid}
								onopenrebaseeditor={(target) => rebase.open(target)}
								onopenmessageeditor={handleOpenMessageEditor}
								tabActive={tabActive && !graphCovered}
								commentCounts={presentation.byCommit}
								commentTallies={presentation.tallyByCommit}
								{reviewComments}
								compareOids={navigation.compared}
								visibilityResolved={refVisibilityResolved}
								repoListenerSettled={signals.listening}
							/>
						</div>
					</div>
					{#if versionShown && !showRebaseEditor}
						{@render fileVersion()}
					{/if}
				</div>
			</div>
			<Splitter
				variant="pane"
				aria-label="Resize detail pane"
				value={sidePanes.detailPane.width}
				min={0}
				max={sidePanes.detailPane.max}
				hidden={reviewMode}
				onstep={sidePanes.detailPane.step}
				ontoggle={sidePanes.detailPane.toggle}
				onmousedown={sidePanes.detailPane.startResize}
			/>
			<div
				class="relative shrink-0 overflow-hidden flex flex-col"
				style:width="{sidePanes.detailPane.width}px"
				hidden={reviewMode}
				{@attach inertWhile(rightPaneCollapsed)}
			>
				<div
					class="flex min-h-0 flex-1 flex-col overflow-hidden"
					class:invisible={versionShown && !showRebaseEditor}
					{@attach inertWhile(versionShown && !showRebaseEditor)}
				>
					<CommitPane
						commit={commitSelection}
						{comparison}
						{navigation}
						{panels}
						{detailContext}
						pagerKeys={tabActive && !reviewMode && !showRebaseEditor}
						onfilehistory={pressFileHistory}
					>
						{#if savedDraft.loaded}
							<MergeDraftRecovery
								paths={staging.unlistedDrafts}
								onrecover={(path) => staging.open(path, "conflicted")}
							/>
							<StagingPanel
								{mergePicks}
								bind:this={stagingPanelRef}
								{repoPath}
								currentBranch={headBranch}
								{commitFormSession}
								onfileselect={(path, kind) => staging.open(path, kind)}
								ondraftsummaryfocuschange={(focused) =>
									(draftSummaryFocused = focused)}
								onfileadvance={(path, kind) => {
									if (
										selectedFile?.path === path &&
										selectedFile?.kind === kind
									) {
										staging.advanceFrom(path, kind);
									}
								}}
								selectedPath={selectedFile?.path ?? null}
								selectedKind={selectedFile?.kind ?? null}
								onstatuschange={(status) => staging.follow(status)}
								{treeViewEnabled}
								ontreeviewtoggle={handleTreeViewToggle}
								onopenmessageeditor={handleOpenMessageEditor}
								{reviewComments}
								commentCounts={presentation.byFile}
								commentTallies={presentation.tallyByFile}
								onfilehistory={pressFileHistory}
							/>
						{/if}
					</CommitPane>
				</div>
				{#if versionShown && !showRebaseEditor}
					<div class="absolute inset-0 flex flex-col">
						<VersionCommit
							commitDetail={versionRead.content?.detail ?? null}
							history={fileHistory}
							{panels}
							{detailContext}
						/>
					</div>
				{/if}
			</div>
		</div>
		{#if showRebaseEditor}
			<InteractiveRebase
				bind:this={rebaseView}
				{rebase}
				{panels}
				{repoPath}
				keysActive={tabActive}
				diffOptions={buildDiffOptions}
				detailPane={sidePanes.rebaseDetailPane}
				detailPaneCollapsed={rightPaneCollapsed}
				diffContext={{
					...diffContext,
					takesComments: diffTakesComments({
						compare: false,
						reviewMode: false,
						threadsHidden: reviewThreadsHidden,
					}),
					viewComments: rebaseViewComments,
					composerSession: composerFor(rebase.composerTarget),
					composerTarget: rebase.composerTarget,
				}}
				{detailContext}
				{onready}
			/>
		{/if}
	</main>
</div>

<!-- The version a history shows, over the code the reader came from, which
     stays mounted under it. -->
{#snippet fileVersion()}
	<div class="absolute inset-0">
		<LazyView load={panels.FileVersionView} label="file version">
			{#snippet children(FileVersionView)}
				<FileVersionView
					bind:this={fileVersionView}
					visit={fileHistory}
					read={versionRead}
					{repoPath}
					{diffPreferences}
					{contentMode}
					{oncontentmodechange}
					resumeAt={leftHistory.versionLine}
					{reviewFilter}
					keysActive={tabActive}
				/>
			{/snippet}
		</LazyView>
	</div>
{/snippet}

{#if finder.shown}
	{@const { purpose, files } = finder.shown}
	<FileFinder
		{files}
		commentCounts={presentation.byCurrentFile}
		commentTallies={presentation.tallyByCurrentFile}
		{purpose}
		onselect={(path) => openFoundFile(path, purpose)}
		onclose={() => finder.close()}
	/>
{/if}

<MessageEditor bind:this={messageEditorRef} title={editorTitle} />
