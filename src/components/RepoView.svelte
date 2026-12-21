<script module lang="ts">
/** How long the read of a pressed commit may go on before the details pane
 *  says it is loading that commit. A read that is over sooner shows no sign,
 *  so a repository on this machine does not flash one at every press. */
export const COMMIT_READ_MOMENT_MS = 300;
</script>

<script lang="ts">
import { listen } from "@tauri-apps/api/event";
import { onDestroy, onMount, tick, untrack } from "svelte";
import { buildTree, collectFilePaths } from "../lib/build-tree.js";
import {
	type CoalescedTask,
	createCoalescedTask,
} from "../lib/coalesced-task.js";
import { buildCommentCounts } from "../lib/comment-counts.js";
import {
	commentsForView,
	type PanelDiffKind,
	type ViewDescriptor,
} from "../lib/comment-matching.js";
import { CommitFormSession } from "../lib/commit-form-session.svelte.js";
import { computeCommitNav } from "../lib/commitNav.js";
import {
	type ComparePair,
	cmdClick,
	plainClick,
	type SelectionState,
	type SelectModifiers,
	shiftClick,
} from "../lib/compare-select.js";
import { Comparison } from "../lib/comparison.svelte.js";
import { resolveDiffTarget } from "../lib/diff-in-view.js";
import type { DiffPreferences } from "../lib/diff-preferences.svelte.js";
import { errorMessage, reportErrorToast } from "../lib/error-report.js";
import type { FinderPurpose } from "../lib/file-finder.js";
import { GitFileHistories } from "../lib/file-history.js";
import { historyPlacement } from "../lib/file-history-placement.js";
import {
	FileHistoryVisit,
	type PressTarget,
} from "../lib/file-history-visit.svelte.js";
import {
	atEitherPath,
	displayPath,
	fileKey,
	gitPathArgument,
	listsSameFiles,
} from "../lib/file-status.js";
import { GitFileVersions, VersionRead } from "../lib/file-version.svelte.js";
import { openFocusedFind } from "../lib/find-scope.js";
import { inertWhile } from "../lib/inert-while.js";
import { isTrunkError, safeInvoke } from "../lib/invoke.js";
import { focusInEditable, keyInDialog } from "../lib/keyboard.js";
import { type LoadedDiff, modeFor } from "../lib/loaded-diffs.js";
import {
	failedForNoConnection,
	machineConnections,
} from "../lib/machine-connections.svelte.js";
import {
	createMergePicks,
	type MergePicksStore,
	mergeDraftBlocker,
} from "../lib/merge-picks.js";
import { createOwnedTimer } from "../lib/owned-timer.js";
import { machineOf } from "../lib/path.js";
import { span } from "../lib/perf.js";
import type { RemoteState } from "../lib/remote-state.svelte.js";
import {
	requestRepoChange,
	subscribeToRepoChanges,
} from "../lib/repo-change-subscription.js";
import { afterRev, beforeRev } from "../lib/rev-spec.js";
import { getDraft } from "../lib/review-comment-actions.js";
import { createReviewComments } from "../lib/review-comments.svelte.js";
import {
	batchCommitHashLookups,
	provideReviewCommitLinks,
} from "../lib/review-commit-links.svelte.js";
import {
	createReviewEditorStore,
	type ReviewComposerTarget,
	type ReviewEditorHost,
	type ReviewEditorStore,
} from "../lib/review-editors.svelte.js";
import {
	ALL_THREADS,
	badgeToneForThread,
	combineReviewTone,
	countBadgeThreads,
} from "../lib/review-filter.js";
import {
	createReviewSession,
	type ReviewJump,
	reviewJumpFor,
} from "../lib/review-session.svelte.js";
import { initials, provideReviewer } from "../lib/reviewer.svelte.js";
import {
	RevisionDetails,
	readCommitDetails,
	readFirstParent,
} from "../lib/revision-details.svelte.js";
import {
	fileFromCurrentRead,
	RevisionDiff,
	type RevisionFileRequest,
} from "../lib/revision-diff.svelte.js";
import { sameData } from "../lib/same-data.js";
import { getScheduler } from "../lib/scheduler.js";
import {
	type ChangedFile,
	type DiffSides,
	type ShownFile,
	shownFileOf,
} from "../lib/shown-file.js";
import {
	createSidePanes,
	reportPaneLayoutUnsaved,
} from "../lib/side-panes.svelte.js";
import {
	type CommitDraft,
	changeTreeViewEnabled,
	clearCommitDraft,
	clearReviewUpdateSnapshot,
	flushCommitDraftForUpdate,
	flushReviewComposerForUpdate,
	getCommitDraft,
	getReviewUpdateSnapshot,
	setCommitDraft,
	setLeftPaneWidth,
	setRightPaneWidth,
	treeViewPreference,
} from "../lib/store.js";
import { diffTakesComments } from "../lib/takes-comments.js";
import {
	foundBefore,
	foundPinned,
	readPinnedLines,
	threadHistory,
} from "../lib/thread-history.js";
import { clearErrorsSaying, showToast } from "../lib/toast.svelte.js";
import type {
	ContentMode,
	DiffRequestOptions,
	FileDiff,
	GraphCommit,
	GraphResponse,
	RebaseBase,
	RebasePreviewTarget,
	RebaseTodo,
	ReviewFilter,
	ReviewTone,
	Side,
	Thread,
	ThreadFilter,
	TrackedFile,
	WipStats,
	WorkingTreeStatus,
} from "../lib/types.js";
import Button from "../lib/ui/Button.svelte";
import Splitter from "../lib/ui/Splitter.svelte";
import StatusLine from "../lib/ui/StatusLine.svelte";
import { registerUpdateParticipant } from "../lib/updates-context.js";
import { isUpdateFrozen } from "../lib/updates-lifecycle.js";
import { restoreReviewUpdateComposer } from "../lib/updates-review.js";
import { type UncommittedCounts, uncommittedCount } from "../lib/wip-row.js";
import BranchSidebar from "./BranchSidebar.svelte";
import type CommitDetail from "./CommitDetail.svelte";
import CommitDetailLoading from "./CommitDetailLoading.svelte";
import CommitGraph from "./CommitGraph.svelte";
import type { StagingAction, StagingSide } from "./DiffPanel.svelte";
import FileFinder from "./FileFinder.svelte";
import FileHistoryPanel from "./FileHistoryPanel.svelte";
import HistoryReturn from "./HistoryReturn.svelte";
import LazyView from "./LazyView.svelte";
import MachineBand from "./MachineBand.svelte";
import MessageEditor from "./MessageEditor.svelte";
import PathHistory from "./PathHistory.svelte";
import PushRecoveryPrompt from "./PushRecoveryPrompt.svelte";
import { repoPanels } from "./repo-panels.js";
import StagingPanel from "./StagingPanel.svelte";

interface DirtyCounts extends UncommittedCounts {
	modified: number;
	new: number;
	deleted: number;
	renamed: number;
	typechange: number;
}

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
	// Reports whether the active review tab's center pane is showing the review PANEL
	// (vs. a diff) up to App, so the Toolbar Review button shares one source of truth
	// with what's rendered: it's lit only when the panel shows, and a click while a
	// diff is up returns to the panel rather than ending the session.
	onreviewpanelshowingchange: (showing: boolean) => void;
	// Reports both Toolbar badge counts up to App: `view` is the current view's
	// comment count (show-comments toggle badge), `total` is the whole session's
	// (Review button badge). The predicate (which view's count to report) lives
	// here because RepoView owns the view state. Optional so the gate stays green
	// until App provides it.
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

const repoNotification = createCoalescedTask(scheduler, async () => {
	handleRefresh();
});

// The rendered-markdown view refetches off this token rather than through the
// selected-diff task, so it needs its own coalesced task to stay behind the
// same path gate as the rest of the open file's work (TRUNK-232).
const displayedDiffNotification = createCoalescedTask(scheduler, async () => {
	diffRefreshToken += 1;
});

const reviewSession = createReviewSession();

// The single reactive comments source for this tab (plan §3). Lifted here so
// ReviewPanel, DiffPanel/diff views, and CommitDetail all read one store with
// one reviews-changed subscription. repoPath is stable for this tab's RepoView
// instance (App keys it by tab.id), so the one-time capture is intentional;
// the rune owns its own listener teardown via destroy().
const reviewComments = createReviewComments(
	untrack(() => repoPath),
	scheduler,
);
$effect(() => reviewComments.setActive(tabActive));
const reviewEditors: ReviewEditorStore = createReviewEditorStore();

// The review draws the reviewer by their initials, read once from the name the
// repository signs commits with. A repo with no name set, or a read that fails,
// leaves the person glyph, which is all the initials would replace.
let reviewerName = $state<string | null>(null);
void safeInvoke<string | null>("get_user_name", {
	path: untrack(() => repoPath),
})
	.then((name) => {
		reviewerName = name ?? null;
	})
	.catch(() => {});
provideReviewer({
	get initials() {
		return reviewerName === null ? null : initials(reviewerName);
	},
});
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

// DiffPanel ref for jump-to-range scroll+highlight.
let diffPanelRef = $state<{
	openFind(): void;
	jumpToThread: (
		thread: Thread,
		startLine: number,
		endLine: number,
		side: Side,
	) => void;
} | null>(null);

let pendingReviewJump = $state.raw<{
	thread: Thread;
	target: ReviewJump;
	isCurrent: () => boolean;
} | null>(null);

$effect(() => {
	const jump = pendingReviewJump;
	const panel = diffPanelRef;
	if (!jump) return;

	const { path, startLine, endLine, side } = jump.target;
	if (!showDiff || !jump.isCurrent() || path !== selectedDiffPath) {
		pendingReviewJump = null;
		return;
	}

	if (!panel) return;

	pendingReviewJump = null;
	requestAnimationFrame(() => {
		if (panel !== diffPanelRef || !jump.isCurrent()) return;

		panel.jumpToThread(jump.thread, startLine, endLine, side);
	});
});

function handleReviewJump(thread: Thread) {
	const target = reviewJumpFor(thread);
	if (!target) return;

	if (target.commitOid === null) {
		void openReviewFile(thread, target);
	} else {
		void selectCommitIdempotent(target.commitOid, {
			kind: "review",
			thread,
			target,
		});
	}
}

async function openReviewFile(thread: Thread, target: ReviewJump) {
	const read =
		target.commitOid === null
			? openCurrentFile(target.path)
			: selectCommitFileIdempotent(target.path);
	const stillSelected = snapshotNavigationIntent();
	const isCurrent = () => stillSelected() && reviewJumpActive(thread);

	await read;
	if (!isCurrent()) return;

	pendingReviewJump = { thread, target, isCurrent };
}

function reviewJumpActive(thread: Thread) {
	return (
		reviewActive &&
		reviewMode &&
		reviewSession.state.rightPaneMode === "diff" &&
		reviewComments.shownReviewId === thread.review_id
	);
}

// The graph is not on screen in review mode, so a commit-header click leaves
// review mode before selecting the commit.
async function handleReviewJumpToCommit(oid: string) {
	cancelPendingCommitSelection();
	const isCurrent = snapshotNavigationIntent();
	requestedCommitOid = oid;
	onleavereview();
	await tick();
	if (!isCurrent()) return;

	await navigateToCommit(oid);
}

// Per-repo state
let refreshSignal = $state(0);
let graphRefreshSignal = $state(0);
let consumedGraphRefreshSignal = $state(0);
let worktreeRefreshSignal = $state(0);
let sidebarRefreshSignal = $state(0);
let refreshImmediately = $state(false);
let cachedGraphRevision = $state<number | undefined>();
let pendingRefsRevision = $state<number | undefined>();
const resolveReviewHashes = $derived.by(() => {
	// A fetch or history change can make a previously missing hash available.
	void refreshSignal;
	void cachedGraphRevision;
	const path = repoPath;
	return batchCommitHashLookups((hashes) =>
		safeInvoke<Record<string, string>>("resolve_commit_hashes", {
			path,
			hashes,
		}),
	);
});
provideReviewCommitLinks({
	resolve: (hashes) => resolveReviewHashes(hashes),
	navigate(oid) {
		if (!tabActive) return;
		if (showRebaseEditor) void handleRebaseFocusChange(oid);
		else if (reviewMode) void handleReviewJumpToCommit(oid);
		else void navigateToCommit(oid);
	},
});
let dirtyCounts = $state<DirtyCounts>({
	staged: 0,
	unstaged: 0,
	conflicted: 0,
	modified: 0,
	new: 0,
	deleted: 0,
	renamed: 0,
	typechange: 0,
});
// Monotonic token so an out-of-order dirty-count response can't clobber a newer one.
// Graph layout now depends on this value, so a stale one freezes a layout that
// disagrees with the worktree until the next fs event.
let dirtyCountsSeq = 0;
let headBranch = $state<string | undefined>(undefined);
const commitFormSession = new CommitFormSession();
let draftSummaryFocused = $state(false);
let draftLoaded = $state(false);
const treeViewEnabled = $derived($treeViewPreference.value);

// Staging file selection (from StagingPanel)
interface StagingFileSelection {
	path: string;
	kind: "unstaged" | "staged" | "conflicted";
}

let selectedFile = $state<StagingFileSelection | null>(null);
// Replace this array wholesale: $state.raw ignores an in-place mutation, so a
// push here updates nothing on screen.
let stagingDiffFiles = $state.raw<FileDiff[]>([]);
let stagingDiffLoading = $state(false);
let stagingDiffError = $state<string | null>(null);
let stagingDiffMode = $state<ContentMode | null>(null);
let selectGeneration = 0;

/** Why a pane is read: the user opened what it shows, something the user did
 *  reads it again, or the repository changed under it, which nobody asked for. */
type ReadCause = "opened" | "reloaded" | "repository changed";

interface SelectedDiffLoad {
	path: string;
	kind: "unstaged" | "staged";
	options: DiffRequestOptions;
	generation: number;
	cause: ReadCause;
	mode: ContentMode;
}

let pendingSelectedDiff: SelectedDiffLoad | null = null;
const selectedDiffRefresh = createCoalescedTask(
	scheduler,
	readSelectedFileDiff,
);
// Bumped on every coalesced repo-changed notification so the rendered-markdown preview
// refetches alongside Source's fileDiffs (the fs watcher only reaches Source's
// data path; the preview holds its own fetch).
let diffRefreshToken = $state(0);
let cachedStatus = $state<WorkingTreeStatus | null>(null);
let stagingPanelRef = $state<StagingPanel | null>(null);

// File finder (TRUNK-154.2): reaching a tracked file no pending change touches.
// The picked file opens in the full-file view under its own diff kind, which
// carries no view oid, so no comment renders against it and the Comment
// affordance stays gated until the content pin lands (TRUNK-154.3).
interface FileFinderRequest {
	repo: string;
	files: TrackedFile[] | null;
	purpose: FinderPurpose;
}

interface FileFinderReview {
	activeReviewId: string | null;
	shownReviewId: string | null;
}

let finder = $state.raw<FileFinderRequest | null>(null);
let finderReview = $state.raw<FileFinderReview | null>(null);
let selectedCurrentFile = $state<string | null>(null);
let currentFileDiffs = $state.raw<FileDiff[]>([]);
let currentFileLoading = $state(false);
let currentFileError = $state<string | null>(null);

// The open current file is read by two callers — the finder's pick and every
// repository change under it — through one coalesced owner, so a burst of
// events cannot put two reads of the same file in flight. `generation` is the
// selection's lifetime: closing the view, picking another file and teardown all
// advance it, so a read in flight when the user leaves is dropped rather than
// painted over whatever they left for. Leaving a file and returning to it lands
// on a new generation, so the earlier response stays rejected even though the
// path matches again.
interface CurrentFileLoad {
	path: string;
	generation: number;
	cause: ReadCause;
}

let currentFileGeneration = 0;
let pendingCurrentFile: CurrentFileLoad | null = null;
const currentFileRefresh = createCoalescedTask(scheduler, readCurrentFile);

function restoredFinderReview(): FileFinderReview | null {
	if (reviewComments.revision === 0) return null;

	return {
		activeReviewId: reviewComments.activeReviewId,
		shownReviewId: reviewComments.shownReviewId,
	};
}

function finderScopeMatches(request: FileFinderRequest): boolean {
	if (!repoViewActive || request.repo !== repoPath) return false;
	if (request.purpose === "history") return historyFinderAvailable;

	return (
		finderAvailable &&
		(finderReview === null ||
			(finderReview.activeReviewId === reviewComments.activeReviewId &&
				finderReview.shownReviewId === reviewComments.shownReviewId))
	);
}

function closeFileFinder() {
	finder = null;
	finderReview = null;
}

async function openFileFinder(purpose: FinderPurpose) {
	const available =
		purpose === "history" ? historyFinderAvailable : finderAvailable;
	if (!available || finder !== null) return;

	const request: FileFinderRequest = {
		repo: repoPath,
		files: null,
		purpose,
	};
	finderReview = restoredFinderReview();
	finder = request;

	try {
		const files = await safeInvoke<TrackedFile[]>("list_tracked_files", {
			path: request.repo,
		});
		if (finder === request && finderScopeMatches(request)) {
			finder = { ...request, files };
		}
	} catch (e) {
		if (finder !== request || !finderScopeMatches(request)) return;

		closeFileFinder();
		reportErrorToast(e, "Could not list this repository's files");
	}
}

/** Reads the file the current-file selection names, for whichever caller asked
 *  last. Navigation belongs to the explicit open below, never to this: a
 *  refresh that cleared selections or re-showed the diff would move the user
 *  off whatever they had picked since. */
async function readCurrentFile(): Promise<void> {
	const load = pendingCurrentFile;
	if (!load) return;
	const repo = repoPath;
	const loadIsCurrent = () =>
		repoViewActive &&
		repo === repoPath &&
		load.generation === currentFileGeneration &&
		selectedCurrentFile === load.path;

	try {
		const result = await safeInvoke<FileDiff[]>("open_current_file", {
			path: repo,
			filePath: load.path,
		});
		if (!loadIsCurrent()) return;
		// A fresh array, even of identical data, resets the pane's selection and
		// folds. Every index write re-reads the open file, so only a real change
		// may replace it.
		if (!sameData(currentFileDiffs, result)) currentFileDiffs = result;
		currentFileError = null;
	} catch (error) {
		if (!loadIsCurrent()) return;
		if (load.cause === "repository changed" && failedForNoConnection(error))
			return;

		if (load.cause === "opened")
			reportErrorToast(error, `Could not open ${load.path}`);
		// A file that has gone, or has stopped being readable, keeps its selected
		// path and shows the pane's error with a retry. Dropping the payload is
		// what stops the user selecting lines that are no longer in the file.
		currentFileDiffs = [];
		currentFileError = loadErrorMessage(error);
	} finally {
		if (loadIsCurrent()) currentFileLoading = false;
	}
}

function prepareCurrentFileRead(path: string, cause: ReadCause): void {
	pendingCurrentFile = {
		path,
		generation: currentFileGeneration,
		cause,
	};
	currentFileLoading = true;
	if (cause !== "repository changed") currentFileError = null;
}

function openFoundFile(path: string, purpose: FinderPurpose) {
	if (purpose === "history")
		pressFileHistory({ side: { type: "workingTree" }, path });
	void openCurrentFile(path);
}

async function openCurrentFile(filePath: string) {
	cancelPendingCommitSelection();
	closeFileFinder();
	currentFileGeneration += 1;
	currentFileDiffs = [];
	prepareCurrentFileRead(filePath, "opened");
	selectedCurrentFile = filePath;
	setStagingSelection(null);
	clearCommitFileDiff();
	compareDiff.close();
	if (reviewSession.state.reviewActive) reviewSession.showDiff();
	await currentFileRefresh.run();
}

function closeCurrentFile() {
	currentFileGeneration += 1;
	pendingCurrentFile = null;
	selectedCurrentFile = null;
	currentFileDiffs = [];
	currentFileLoading = false;
	currentFileError = null;
}

// Commit selection (from CommitGraph)
let historyPath = $derived.by((): string | null => {
	void repoPath;
	void tabActive;
	return null;
});

function openPathHistory(path: string) {
	historyPath = path;
}

async function openHistoryCommit(oid: string, path: string) {
	historyPath = null;
	await selectCommitIdempotent(oid, { kind: "history", path });
}

// A file's history through its renames, and the version of the file the reader
// stepped to in it, which takes the center over the diff they came from.
const fileHistory = $derived(
	new FileHistoryVisit({ histories: new GitFileHistories(repoPath) }),
);
const fileVersions = $derived(new GitFileVersions(repoPath));
const versionShown = $derived(fileHistory.version !== null);
// The version on show and its commit, which the commit pane shows beside it.
const versionRead = $derived(new VersionRead({ versions: fileVersions }));
const versionFiles = $derived.by((): FileDiff[] => {
	const files = fileHistory.changedFiles;
	return files?.status === "ready" ? [...files.files] : [];
});

// A version opens its commit in the detail pane, as choosing a commit does.
$effect(() => {
	if (!versionShown) return;

	untrack(() => {
		if (rightPaneCollapsed && !reviewMode) onrightpanecollapsedchange(false);
	});
});
let fileVersionView = $state<{ openFind(): void } | null>(null);

function pressHistory(target: PressTarget) {
	historyPath = null;
	void fileHistory.press(target);
}

function pressFileHistory(shown: ShownFile) {
	pressHistory({ kind: "file", shown });
}

/** Presses for the history of a file a commit's or a comparison's list shows,
 *  on the side its diff would name, so the two agree on what is open. */
function pressListedFileHistory(sides: DiffSides, file: ChangedFile) {
	const shown = shownFileOf(sides, file);
	if (shown !== null) pressFileHistory(shown);
}

/** Presses for the history of what a review thread comments on, reading
 *  first where the thread names its lines only through another version. */
function pressThreadHistory(thread: Thread) {
	const history = threadHistory(thread);
	if (history === null) return;
	if (history.read === "nothing") {
		pressHistory(history.target);
		return;
	}

	historyPath = null;
	const path = repoPath;
	const find =
		history.read === "parent"
			? async () => {
					const { place } = history;
					const oid = place.anchor.commit_oid;
					return foundBefore(place, await readFirstParent({ path, oid }));
				}
			: async () => {
					const { pin } = history;
					return foundPinned(pin, await readPinnedLines(path, pin));
				};
	void fileHistory.pressFound(history.asked, find);
}

// The toolbar's history of the file a diff shows, closed by a second press.
function toggleShownFileHistory(shown: ShownFile) {
	if (fileHistory.presses({ kind: "file", shown })) fileHistory.close();
	else pressFileHistory(shown);
}

function showVersionInGraph(commit: string) {
	const diff = shownDiff();
	fileHistory.leave(() =>
		diff === null ? Promise.resolve() : reopenDiff(diff),
	);
	handleDiffClose();
	if (reviewMode) void handleReviewJumpToCommit(commit);
	else void navigateToCommit(commit);
}

/** A diff the center shows, by what opens it again. */
type ShownDiff =
	| {
			readonly kind: "comparison";
			readonly selection: SelectionState;
			readonly path: string;
	  }
	| { readonly kind: "commit"; readonly commit: string; readonly path: string }
	| { readonly kind: "working tree"; readonly selection: StagingFileSelection }
	| { readonly kind: "current file"; readonly path: string };

function shownDiff(): ShownDiff | null {
	if (selectedCompareFile !== null && requestedCompare !== null) {
		const selection = {
			selectedOid: requestedCommitOid,
			compare: requestedCompare,
		};
		return { kind: "comparison", selection, path: selectedCompareFile };
	}
	if (selectedCommitFile !== null && selectedCommitOid !== null)
		return {
			kind: "commit",
			commit: selectedCommitOid,
			path: selectedCommitFile,
		};
	if (selectedFile !== null)
		return { kind: "working tree", selection: selectedFile };
	if (selectedCurrentFile !== null)
		return { kind: "current file", path: selectedCurrentFile };

	return null;
}

async function reopenDiff(diff: ShownDiff): Promise<void> {
	switch (diff.kind) {
		case "comparison":
			await applySelection(diff.selection);
			await handleCompareFileSelect(diff.path);
			return;
		case "commit":
			await selectCommitIdempotent(diff.commit, {
				kind: "history",
				path: diff.path,
			});
			return;
		case "working tree":
			await handleFileSelect(diff.selection.path, diff.selection.kind);
			return;
		case "current file":
			await openCurrentFile(diff.path);
	}
}

async function openRequestedCommitFile(request: CommitFileRequest) {
	if (request.kind === "review") {
		await openReviewFile(request.thread, request.target);
		return;
	}

	// Resolve the requested file against this commit, including the old side
	// of a rename. Ordinary commit navigation remembers the previously open file.
	const file = atEitherPath(commitFileDiffs, request.path);
	if (!file || selectedCommitOid === null) {
		clearCommitFileDiff();
		return;
	}

	await Promise.all([
		selectCommitFileIdempotent(fileKey(file)),
		commitGraphRef?.scrollToOid(selectedCommitOid, snapshotNavigationIntent()),
	]);
}

let selectedCommitOid = $state<string | null>(null);
let requestedCommitOid = $state<string | null>(null);
const historyDetails = new RevisionDetails();
const commitDetail = $derived(historyDetails.detail);
// What draws those details. A press reads it along with them, so the pane has
// one thing to wait for and one sign to wait behind.
let CommitDetailView = $state.raw<typeof CommitDetail | null>(null);
const commitFileDiffs = $derived(historyDetails.files);
const activeRepository = () => (repoViewActive ? repoPath : null);
const commitDiff = new RevisionDiff({
	repository: activeRepository,
	source: () => selectedCommitOid,
	files: () => commitFileDiffs,
	read: requestCommitFileDiff,
});
const selectedCommitFile = $derived(commitDiff.path);

type CommitFileRequest =
	| { readonly kind: "history"; readonly path: string }
	| {
			readonly kind: "review";
			readonly thread: Thread;
			readonly target: ReviewJump;
	  };

// Presses on the same commit share its metadata read. The last press chooses
// the file to open, including when the read resumes after a disconnect.
let commitSelectGeneration = 0;
let commitRead = $state.raw<{
	readonly oid: string;
	readonly file?: CommitFileRequest;
	readonly landed: Promise<void>;
} | null>(null);

$effect(() => {
	const file = commitRead?.file;
	if (file?.kind === "review" && !reviewJumpActive(file.thread)) {
		untrack(cancelPendingCommitSelection);
		reviewSession.showPanel();
	}
});

// The machine the pressed commit's read waits for, once that read failed
// because the machine could not be reached or its connection ended first. The
// press stands, and the read is made again as soon as the machine is connected.
let commitReadAwaits = $state<string | null>(null);
const connections = machineConnections();
let navigationIntent = 0;

// Dismiss a blocked close's warning when it no longer lists the current drafts.
$effect(() => {
	const reason = mergeDraftBlocker(
		mergePicks,
		repoPath,
		"closing this repository",
	);
	if (reason) return () => clearErrorsSaying(reason);
});

const unlistedDrafts = $derived.by(() => {
	if (!repoPath || !cachedStatus) return [];
	const conflicted = new Set(cachedStatus.conflicted.map((file) => file.path));
	return mergePicks
		.draftPaths(repoPath)
		.filter(
			(path) => !conflicted.has(path) && !mergePicks.isSaving(repoPath, path),
		);
});

const comparison = new Comparison(activeRepository, buildDiffOptions);
const requestedCompare = $derived(comparison.requested);
const compare = $derived(comparison.details.pair);
const compareDiff = comparison.diff;
const selectedCompareFile = $derived(compareDiff.path);
let compareOids = $derived<ReadonlySet<string>>(
	new Set(requestedCompare?.picked ?? []),
);

// The WIP-inclusive display list + pagination state CommitGraph reports via
// oncommitschange, cached here so commitNav below is computed from the rows the
// graph last reported, the same while a diff, the review panel or the rebase
// editor covers it. Raw, like CommitGraph's own list: the rows are replaced,
// never edited, and a proxy on each would tax every walk commitNav makes.
let graphDisplayItems = $state.raw<GraphCommit[]>([]);
let graphHasMore = $state(false);
let commitNav = $derived(
	computeCommitNav(graphDisplayItems, selectedCommitOid ?? null, graphHasMore),
);
let requestedCommitNav = $derived(
	requestedCommitOid === selectedCommitOid
		? commitNav
		: computeCommitNav(graphDisplayItems, requestedCommitOid, graphHasMore),
);

let commitReadPending = $derived(requestedCommitOid !== selectedCommitOid);
let commitReadOverdue = $state(false);
$effect(() => {
	if (!commitReadPending) return;

	const moment = scheduler.setTimeout(() => {
		commitReadOverdue = true;
	}, COMMIT_READ_MOMENT_MS);
	return () => {
		scheduler.clearTimeout(moment);
		commitReadOverdue = false;
	};
});
let loadingCommitOid = $derived(
	commitReadPending && (commitReadOverdue || commitReadAwaits !== null)
		? requestedCommitOid
		: null,
);
$effect(() => {
	const machine = commitReadAwaits;
	if (machine === null || connections?.notConnected(machine) !== null) return;

	untrack(readPressedCommitAgain);
});

// Diff-in-view navigation (spec 2026-08-18): non-null = mode active. Remembers
// the path last opened (click or auto-open) so a commit switch can reopen it.
let diffInViewPath = $state<string | null>(null);
// True only right after a reconciliation lands on a commit with zero files.
// Not derived: it must stay false during the load gap even though
// commitFileDiffs is momentarily stale/empty.
let commitEmpty = $state(false);

// CommitGraph component ref -- used to call scrollToOid for ref navigation (GRAPH-03)
let commitGraphRef = $state<{
	openFind(): void;
	scrollToOid: (oid: string, isStillRequested?: () => boolean) => Promise<void>;
	showGraph: (graph: GraphResponse) => void;
	loadedRows: () => number;
	forgetRevision: () => void;
} | null>(null);

// Gates CommitGraph's first page load on BranchSidebar's stored-visibility read, so
// the graph never paints open_repo's unfiltered default first (TRUNK-128). Starts
// false on every mount -- RepoView is remounted per repoPath via {#key} in App.svelte,
// so this does not need its own reset effect.
let refVisibilityResolved = $state(false);
// Gates the view's first graph, CommitGraph's first page and BranchSidebar's push
// of the stored set, on this view's repo-changed listener (TRUNK-494).
let repoListenerSettled = $state(false);

// Rebase editor state
let rebasePreview = $state.raw<{
	todo: RebaseTodo;
	base: RebaseBase;
	branchName: string;
} | null>(null);
const showRebaseEditor = $derived(rebasePreview !== null);
// The rebase preview covers the graph, so a history read there offers no way
// to a commit in it.
const showInGraph = $derived(showRebaseEditor ? undefined : showVersionInGraph);
let rebaseOpenSeq = 0;
const rebaseFocus = new RevisionDetails();
const rebaseFocusedCommitDetail = $derived(rebaseFocus.detail);
let rebaseDetailDismissed = $state(false);
const visibleRebaseDetail = $derived(
	rebaseDetailDismissed ? null : rebaseFocusedCommitDetail,
);
const rebaseFocusedFileDiffs = $derived(rebaseFocus.files);
const rebaseFocusedOid = $derived(rebaseFocusedCommitDetail?.oid ?? null);
const rebaseDiff = new RevisionDiff({
	repository: activeRepository,
	source: () => rebaseFocusedOid,
	files: () => rebaseFocusedFileDiffs,
	read: requestCommitFileDiff,
	onError: (error) => reportErrorToast(error, "Failed to load diff"),
});
const rebaseDiffFile = $derived(rebaseDiff.path);
const rebaseFocusedFileSelected = $derived(rebaseDiffFile);
let repoRoot: HTMLDivElement;
let rebasePlan = $state<{ openFind(): void } | null>(null);
let rebaseDiffPanel = $state<{ openFind(): void } | null>(null);
let rebaseFocusLoadSeq = 0;
const rebaseDiffLoading = $derived(rebaseDiff.loading);
const rebaseDiffError = $derived(rebaseDiff.error);
const rebaseDiffMode = $derived(rebaseDiff.mode);
const rebaseShownDiff = $derived(rebaseDiff.shown);

const wipCount = $derived(uncommittedCount(dirtyCounts));

const wipStats = $derived<WipStats>({
	modified: dirtyCounts.modified,
	new: dirtyCounts.new,
	deleted: dirtyCounts.deleted,
	renamed: dirtyCounts.renamed,
	typechange: dirtyCounts.typechange,
	conflicted: dirtyCounts.conflicted,
});

// Center pane: show DiffPanel when a file is selected (from either source),
// or diff-in-view navigation is active (keeps the pane up during the load gap
// and for the empty-commit placeholder).
let showDiff = $derived(
	selectedFile !== null ||
		selectedCommitFile !== null ||
		diffInViewPath !== null ||
		selectedCompareFile !== null ||
		selectedCurrentFile !== null,
);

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
	reviewMode && !(reviewSession.state.rightPaneMode === "diff" && showDiff),
);
const reviewPanelVisible = $derived(
	tabActive && reviewPanelShown && !showRebaseEditor,
);
const finderAvailable = $derived(
	tabActive && reviewActive && reviewPanelShown && !showRebaseEditor,
);
const historyFinderAvailable = $derived(tabActive && !showRebaseEditor);
const finderShown = $derived(finder !== null && finderScopeMatches(finder));

$effect(() => {
	if (!finder) return;

	if (!finderShown) {
		closeFileFinder();
	} else if (finderReview === null) {
		finderReview = restoredFinderReview();
	}
});

let showMergeEditor = $derived(selectedFile?.kind === "conflicted");
// The graph stays mounted under whatever covers the center pane, as a background
// tab stays mounted under the active one, so closing a diff returns to the rows
// and scroll position the user left rather than to the top of a fresh first page.
const graphCovered = $derived(
	reviewPanelShown || showDiff || showRebaseEditor || versionShown,
);

// The rebase preview covers the view and holds a history of its own, in its
// detail pane or below its plan.
const rebaseHistoryPlace = $derived(
	historyPlacement({
		holds: "commit",
		open: !rightPaneCollapsed,
		width: sidePanes.rebaseDetailPane.width,
		resolvingConflict: false,
	}),
);
const historyShown = $derived(fileHistory.shown);
// A file's history takes the sidebar's place, so the code and the commit or
// draft beside it stay as the reader left them.
const historyListed = $derived(historyShown && !showRebaseEditor);
const rebaseHistoryBeside = $derived(
	historyShown && rebaseHistoryPlace === "beside",
);
const rebaseHistoryBelow = $derived(
	historyShown && rebaseHistoryPlace === "below",
);
const HISTORY_MIN = 160;
const HISTORY_MAX = 600;
let historyHeight = $state(280);

function resizeHistory(height: number) {
	historyHeight = Math.max(HISTORY_MIN, Math.min(HISTORY_MAX, height));
}

function startHistoryResize(e: MouseEvent) {
	e.preventDefault();
	const startY = e.clientY;
	const startHeight = historyHeight;

	function onMouseMove(ev: MouseEvent) {
		resizeHistory(startHeight + startY - ev.clientY);
	}
	function onMouseUp() {
		window.removeEventListener("mousemove", onMouseMove);
		window.removeEventListener("mouseup", onMouseUp);
	}
	window.addEventListener("mousemove", onMouseMove);
	window.addEventListener("mouseup", onMouseUp);
}

// The view the Find command searches, named apart from its component so a Find
// pressed while that component's code still loads can wait for it.
type FindRoute = "graph" | "rebase-diff" | "rebase-plan" | "version" | "diff";
const findRoute = $derived<FindRoute | null>(
	!graphCovered
		? "graph"
		: versionShown
			? "version"
			: showRebaseEditor
				? rebaseDiffFile
					? "rebase-diff"
					: "rebase-plan"
				: reviewPanelShown
					? null
					: "diff",
);
let pendingFind = $state<FindRoute | null>(null);

function findTarget(route: FindRoute | null): { openFind(): void } | null {
	if (route === "graph") return commitGraphRef;
	if (route === "rebase-diff") return rebaseDiffPanel;
	if (route === "rebase-plan") return rebasePlan;
	if (route === "version") return fileVersionView;
	if (route === "diff") return diffPanelRef;
	return null;
}

// A Find pressed before its view mounted opens once the view arrives, and is
// dropped when the user moves to another view first.
$effect(() => {
	const route = pendingFind;
	if (route === null) return;

	if (route !== findRoute || !tabActive) {
		pendingFind = null;
		return;
	}
	const target = findTarget(route);
	if (!target) return;

	pendingFind = null;
	untrack(() => target.openFind());
});

onMount(() => {
	let mounted = true;
	const registration = listen("file-history-find", () => {
		if (!mounted || isUpdateFrozen() || keyInDialog()) return;

		void openFileFinder("history");
	}).catch((error: unknown) => {
		reportErrorToast(error, "Could not register the File History command");
	});

	return () => {
		mounted = false;
		void registration.then((unlisten) => unlisten?.());
	};
});

onMount(() => {
	let mounted = true;
	const registration = listen("search-toggle", () => {
		if (!mounted || !tabActive || isUpdateFrozen() || keyInDialog()) return;

		if (openFocusedFind(repoRoot)) return;
		const target = findTarget(findRoute);
		if (target) target.openFind();
		else pendingFind = findRoute;
	}).catch((error: unknown) => {
		reportErrorToast(error, "Could not register the Find command");
	});

	return () => {
		mounted = false;
		void registration.then((unlisten) => unlisten?.());
	};
});

const shownRevisionDiff = $derived(
	selectedCompareFile ? compareDiff : selectedCommitFile ? commitDiff : null,
);
const currentDiffFiles = $derived.by(() => {
	if (shownRevisionDiff) return shownRevisionDiff.shown;

	return !selectedFile && selectedCurrentFile
		? currentFileDiffs
		: stagingDiffFiles;
});

// The current file while it is the one on screen: every other selection
// supersedes it in `currentDiffFiles` above, and the rebase editor covers the
// pane while it is open.
const shownCurrentFile = $derived(
	!showRebaseEditor && !shownRevisionDiff && selectedFile === null
		? selectedCurrentFile
		: null,
);

const diffKind = $derived.by<PanelDiffKind>(() => {
	if (shownRevisionDiff || selectedFile?.kind === "conflicted") return "commit";
	if (selectedFile) return selectedFile.kind;

	return selectedCurrentFile ? "current_file" : "commit";
});

// The new-side path of the file shown in DiffPanel. FileDiff carries only a
// single (current) path — no old/new pair — so Old-side rename comments match
// by this new path and otherwise fall to panel-only (plan §6, acceptable v1).
let selectedDiffPath = $derived(
	selectedCommitFile ?? selectedFile?.path ?? selectedCurrentFile ?? null,
);

const currentSourceMode = $derived(
	shownRevisionDiff
		? shownRevisionDiff.mode
		: selectedFile
			? stagingDiffMode
			: null,
);
const currentSourceError = $derived(
	shownRevisionDiff
		? shownRevisionDiff.error
		: selectedFile
			? stagingDiffError
			: selectedCurrentFile
				? currentFileError
				: null,
);
const currentSourceLoading = $derived(
	shownRevisionDiff
		? shownRevisionDiff.loading
		: selectedFile
			? stagingDiffLoading
			: selectedCurrentFile
				? currentFileLoading
				: false,
);

// The payload on screen answers a different content mode than the one asked
// for, so it is the wrong shape rather than merely old: the viewer hides it
// instead of keeping it up through the fetch (TRUNK-232).
//
// Adding the current-file selection here would read a view that is forced to
// full-file content as one still waiting for the global mode's payload.
let currentSourcePayloadStale = $derived(
	Boolean(shownRevisionDiff || selectedFile) &&
		!currentSourceError &&
		currentSourceMode !== contentMode,
);

// The pane shows the commit selected before a press whose read has gone on for
// long enough that the details pane says it is loading the pressed commit. The
// two panes then speak of one commit, so the diff says it is loading as well. A
// comparison's file is not that commit's, and it supersedes one here as it does
// in currentDiffFiles.
let currentSourceSuperseded = $derived(
	loadingCommitOid !== null &&
		selectedCompareFile === null &&
		(selectedCommitFile !== null || commitEmpty),
);

// ViewDescriptor for the current diff. resolveViewOid handles per-kind OID
// selection (commit→commitOid, unstaged/staged→snapshots, conflicted→null), so
// we only supply the commit oid + the session's current snapshot OIDs.
let viewDescriptor = $derived<ViewDescriptor>({
	kind: diffKind,
	commitOid: commitDetail?.oid ?? null,
	snapshots: reviewComments.snapshots,
});

// The pick of a shown review outlives review mode, so reading
// reviewComments.diffThreads outside it would hide the active review's
// threads, and every new comment, from each ordinary diff.
let diffThreads = $derived(
	reviewMode ? reviewComments.diffThreads : reviewComments.threads,
);

// Comments matching the file currently shown in DiffPanel. Empty when no file
// is selected.
let viewComments = $derived(
	selectedDiffPath && !selectedCompareFile
		? commentsForView(diffThreads, viewDescriptor, selectedDiffPath)
		: [],
);

// Rebase owns a separate focused commit/file pair while its takeover is open.
// Give that pair the same raw-thread matcher as the normal diff so review badges
// and comment cards follow the commit the rebase editor is actually showing.
let rebaseViewDescriptor = $derived<ViewDescriptor>({
	kind: "commit",
	commitOid: rebaseFocusedCommitDetail?.oid ?? null,
	snapshots: reviewComments.snapshots,
});
let rebaseViewComments = $derived(
	rebaseDiffFile
		? commentsForView(
				reviewComments.threads,
				rebaseViewDescriptor,
				rebaseDiffFile,
			)
		: [],
);

const diffComposerTarget = $derived.by((): ReviewComposerTarget => {
	if (showRebaseEditor)
		return {
			context: "rebase",
			kind: "commit",
			commitOid: rebaseFocusedCommitDetail?.oid ?? null,
			compareBaseOid: null,
			filePath: rebaseDiffFile,
		};
	if (diffKind === "commit")
		return {
			context: "normal",
			kind: "commit",
			commitOid: selectedCompareFile
				? (compare?.targetOid ?? null)
				: (selectedCommitOid ?? null),
			compareBaseOid: selectedCompareFile ? (compare?.baseOid ?? null) : null,
			filePath: selectedCompareFile ?? selectedDiffPath,
		};
	return {
		context: "normal",
		kind: diffKind,
		commitOid: null,
		compareBaseOid: null,
		filePath: selectedDiffPath,
	};
});
const diffComposerSession = $derived(
	reviewEditors.composer(diffComposerTarget, reviewComments.activeReviewId),
);

// One presentation projection feeds every count surface. The manager remains
// raw so lifecycle actions, copy/end, and review inventory never lose settled
// threads when a filter changes.
let presentation = $derived(
	buildCommentCounts(
		reviewComments.threads,
		reviewComments.snapshots,
		reviewFilter,
	),
);

function toneForThreads(
	threads: Thread[],
	filter: ReviewFilter,
): ReviewTone | null {
	let tone: ReviewTone | null = null;
	for (const thread of threads) {
		const next = badgeToneForThread(thread, filter);
		if (next !== null) tone = combineReviewTone(tone, next);
	}
	return tone;
}

// Only the comments governed by the current pane receive the small toolbar
// badge. The same thread set feeds both its count and its tone.
let currentViewComments = $derived.by<Thread[]>(() => {
	if (requestedCompare) return [];
	if (showRebaseEditor) {
		if (rebaseDiffFile) return rebaseViewComments;
		if (visibleRebaseDetail) {
			return reviewComments.threads.filter(
				(t) => t.anchor === null && t.commit_oid === visibleRebaseDetail?.oid,
			);
		}
		return [];
	}
	if (showDiff && selectedDiffPath) return viewComments;
	const selectedCommit = commitDetail;
	if (selectedCommitOid && selectedCommit) {
		return reviewComments.threads.filter(
			(t) => t.anchor === null && t.commit_oid === selectedCommit.oid,
		);
	}
	return [];
});

let inlineCommentCount = $derived(
	countBadgeThreads(currentViewComments, reviewFilter),
);

let inlineCommentTone = $derived(
	toneForThreads(currentViewComments, reviewFilter),
);

// Total threads in the active review, for the Review button badge — independent
// of which pane the user is looking at and of hiding review threads, like the
// panel it opens. 0 with no threads, so the badge hides.
let reviewCommentTotal = $derived(
	countBadgeThreads(reviewComments.threads, threadFilter),
);
let reviewCommentTone = $derived(
	toneForThreads(reviewComments.threads, threadFilter),
);

// Report both counts up through untrack: App's setCommentCounts copies the
// counts map (`new Map(commentCounts)`) before writing it, so calling the
// callback inside a tracked effect would make this effect depend on the very
// state it writes → effect_update_depth_exceeded. Reading both derived values
// before the untrack callback keeps the report one-way yet re-fires when either
// count changes.
$effect(() => {
	const view = inlineCommentCount;
	const total = reviewCommentTotal;
	const viewTone = inlineCommentTone;
	const totalTone = reviewCommentTone;
	untrack(() => oncommentcountschange?.({ view, total, viewTone, totalTone }));
});

// The topmost row of HEAD's chain is HEAD itself, detached or not, as the WIP
// row's anchor reads it.
const shownHead = $derived(
	graphDisplayItems.find((c) => c.in_head_chain)?.oid ?? null,
);
$effect(() => {
	const oid = shownHead;
	untrack(() => onshownheadchange?.(oid));
});

async function loadDirtyCounts() {
	const seq = ++dirtyCountsSeq;
	const path = repoPath;
	try {
		const result = await safeInvoke<DirtyCounts>("get_dirty_counts", {
			path,
		});
		if (!repoViewActive || path !== repoPath || seq !== dirtyCountsSeq) return;
		dirtyCounts = result;
		ondirtychange?.(result);
	} catch {
		// non-fatal -- keep previous counts
	}
}

const dirtyCountsRefresh = createCoalescedTask(scheduler, loadDirtyCounts);

onDestroy(() => {
	repoViewActive = false;
	currentFileGeneration += 1;
	repoNotification.dispose();
	displayedDiffNotification.dispose();
	dirtyCountsRefresh.dispose();
	selectedDiffRefresh.dispose();
	currentFileRefresh.dispose();
});

function handleRefresh() {
	fileHistory.localWorkChanged();
	refreshSignal += 1;
	graphRefreshSignal += 1;
	sidebarRefreshSignal += 1;
}

function setStagingSelection(selection: StagingFileSelection | null) {
	selectGeneration += 1;
	pendingSelectedDiff = null;
	selectedFile = selection;
	stagingDiffFiles = [];
	stagingDiffLoading = false;
	stagingDiffError = null;
	stagingDiffMode = null;
}

// A bulk action, a commit or a terminal can move the open file out of the list it
// was opened from. An unstaged or staged file follows itself into
// the other list, and closes when it left both.
function keepSelectionListed(s: WorkingTreeStatus) {
	const selected = selectedFile;
	if (selected === null) return;

	const listed = (kind: keyof WorkingTreeStatus) =>
		s[kind].some((file) => fileKey(file) === selected.path);
	if (listed(selected.kind)) return;

	if (selected.kind === "conflicted") {
		if (
			mergePicks.draftText(repoPath, selected.path) !== undefined ||
			mergePicks.isSaving(repoPath, selected.path)
		)
			return;
		setStagingSelection(null);
		return;
	}

	const other = selected.kind === "unstaged" ? "staged" : "unstaged";
	if (!listed(other)) {
		setStagingSelection(null);
		return;
	}

	setStagingSelection({ path: selected.path, kind: other });
	void refetchFileDiff(selected.path, other);
}

// Every status refresh passes through here, the ones that follow an abort, a
// skip or a Continue included, so the open file is checked against each.
function handleStatusChange(s: WorkingTreeStatus) {
	// Mount already reads the counters once. Only subsequent list changes need
	// another walk; the first staging status is an independent initial read.
	const filesMoved = cachedStatus !== null && !listsSameFiles(cachedStatus, s);
	cachedStatus = s;

	// Staging and discarding emit no repo-changed, so without this the graph's
	// working-tree row keeps its old counts until the file watcher fires.
	if (filesMoved) void dirtyCountsRefresh.run();

	keepSelectionListed(s);
}

function clearCommitFileDiff() {
	commitDiff.close();
	diffInViewPath = null;
	commitEmpty = false;
}

function snapshotNavigationIntent(): () => boolean {
	const intent = navigationIntent;
	const path = repoPath;

	return () =>
		repoViewActive && path === repoPath && intent === navigationIntent;
}

function cancelPendingCommitSelection() {
	commitRead = null;
	commitReadAwaits = null;
	navigationIntent += 1;
	commitSelectGeneration += 1;
	requestedCommitOid = selectedCommitOid;
}

function clearCommit() {
	cancelPendingCommitSelection();
	clearCommitFileDiff();
	requestedCommitOid = null;
	selectedCommitOid = null;
	historyDetails.show(null);
	commitDiff.reset();
}

function buildDiffOptions(): DiffRequestOptions {
	return diffPreferences.requestOptions(contentMode);
}

/** The working-tree paths whose content the open views are showing. */
function openFilePaths(): Set<string> {
	const paths = new Set<string>();
	if (selectedFile && selectedFile.kind !== "conflicted") {
		paths.add(selectedFile.path);
	}
	if (selectedCurrentFile !== null) paths.add(selectedCurrentFile);
	return paths;
}

/**
 * Whether a change confined to `changed` can alter what the open views show. A
 * staged diff reads the index rather than the working tree, and an operation
 * that rewrites HEAD moves what every diff compares against, so any write under
 * `.git` counts alongside a write to the open file itself. An empty `changed`
 * is a change whose extent the writer could not state, so it concerns
 * everything.
 */
function concernsOpenFiles(changed: readonly string[]): boolean {
	if (changed.length === 0) return true;

	const open = openFilePaths();
	return changed.some(
		(path) => open.has(path) || path === ".git" || path.startsWith(".git/"),
	);
}

async function requestStagingFileDiff(
	repo: string,
	kind: "unstaged" | "staged",
	filePath: string,
	options: DiffRequestOptions,
): Promise<FileDiff[]> {
	const files = await safeInvoke<FileDiff[]>(
		kind === "unstaged" ? "diff_unstaged" : "diff_staged",
		{ path: repo, filePath, options },
	);
	// A new rename can land under an already-open ordinary filename.
	if (files.some((file) => file.path_bytes || file.old_path_bytes))
		throw new Error(
			"Working-tree previews require UTF-8 filenames. Use the file list for whole-file changes.",
		);
	return files;
}

function requestCommitFileDiff({
	repository,
	source,
	path,
	options,
}: RevisionFileRequest<string>): Promise<FileDiff[]> {
	return safeInvoke<FileDiff[]>("diff_commit_file", {
		path: repository,
		oid: source,
		filePath: gitPathArgument(path),
		options,
	});
}

async function loadFullFileForComment(
	filePath: string,
): Promise<FileDiff | null> {
	const options = buildDiffOptions();
	if (selectedCompareFile === filePath && compare) {
		return compareDiff.fullFile(filePath, options);
	}

	if (selectedCommitFile === filePath && selectedCommitOid) {
		return commitDiff.fullFile(filePath, options);
	}

	if (selectedFile?.path === filePath && selectedFile.kind !== "conflicted") {
		const fireRepo = repoPath;
		const kind = selectedFile.kind;
		const generation = selectGeneration;

		return await fileFromCurrentRead(
			requestStagingFileDiff(fireRepo, kind, filePath, {
				...options,
				showFullFile: true,
			}),
			filePath,
			() =>
				repoViewActive &&
				repoPath === fireRepo &&
				selectGeneration === generation &&
				selectedFile?.path === filePath &&
				selectedFile.kind === kind,
		);
	}

	return null;
}

function loadErrorMessage(error: unknown): string {
	return errorMessage(error, "Failed to load diff");
}

/** WIP row clicked -- switch to staging view and auto-open right pane if collapsed. */
function handleWipClick() {
	if (requestedCompare !== null) comparison.close();
	clearCommit();
	// Auto-open right pane if collapsed (LAYOUT-01)
	if (rightPaneCollapsed) {
		onrightpanecollapsedchange(false);
	}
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
	cancelPendingCommitSelection();

	if (shownRevisionDiff === compareDiff) compareDiff.close();
	else if (shownRevisionDiff === commitDiff) clearCommitFileDiff();
	else if (selectedFile) setStagingSelection(null);
	else if (selectedCurrentFile) closeCurrentFile();
	else clearCommitFileDiff();
}

function advanceToNextFile(
	currentPath: string,
	section: "unstaged" | "staged" | "conflicted",
) {
	if (!cachedStatus) {
		setStagingSelection(null);
		return;
	}
	const rawFiles =
		stagingPanelRef?.filteredFiles(section) ?? cachedStatus[section];
	// Use the same ordering the visual list uses
	const orderedPaths = treeViewEnabled
		? collectFilePaths(buildTree(rawFiles))
		: rawFiles.map(fileKey);
	const idx = orderedPaths.indexOf(currentPath);
	const nextPath =
		idx >= 0 ? (orderedPaths[idx + 1] ?? orderedPaths[idx - 1]) : undefined;
	// The last file of the unstaged or staged list stays open, and the status
	// that follows the action carries it into the other list, or closes it when
	// it left both. A resolved conflict has no other list to go to.
	if (nextPath) {
		handleFileSelect(nextPath, section);
	} else if (section === "conflicted") {
		setStagingSelection(null);
	}
}

function beginStagingAction(filePath: string, side: StagingSide) {
	const source = selectedFile;
	const repo = repoPath;
	const navigationIsCurrent = snapshotNavigationIntent();
	const isCurrent = () =>
		navigationIsCurrent() &&
		tabActive &&
		!showRebaseEditor &&
		!reviewPanelShown &&
		selectedFile === source &&
		source?.path === filePath &&
		source.kind === side;

	return {
		isCurrent,
		async complete(emptiedBy?: StagingAction) {
			if (!repoViewActive || repo !== repoPath) return;
			fileHistory.localWorkChanged();

			const panel = stagingPanelRef;
			const advance = emptiedBy !== undefined && isCurrent();
			if (advance) {
				advanceToNextFile(filePath, side);
				panel?.optimisticMove(filePath, side, emptiedBy);
			}

			const open = selectedFile;
			let diff: Promise<void> | undefined;
			if (!advance && open?.path === filePath && open.kind !== "conflicted") {
				diffRefreshToken += 1;
				diff = refetchFileDiff(open.path, open.kind);
			}
			const status = panel
				? panel.refreshStatusOrReport()
				: dirtyCountsRefresh.run();

			await Promise.all([diff, status]);
		},
	};
}

function handleFileResolved() {
	if (selectedFile) {
		advanceToNextFile(selectedFile.path, "conflicted");
	} else {
		setStagingSelection(null);
	}
}

async function handleFileSelect(
	path: string,
	kind: "unstaged" | "staged" | "conflicted",
) {
	if (
		displayPath(path) !== path ||
		cachedStatus?.[kind].find((file) => fileKey(file) === path)?.old_path_bytes
	) {
		showToast(
			kind === "conflicted"
				? "Resolve filenames containing non-UTF-8 bytes with Git in the terminal."
				: "Working-tree previews require UTF-8 filenames. Stage, unstage or discard this file from the file list.",
			"error",
		);
		return;
	}
	cancelPendingCommitSelection();
	// Close the review panel (swap to diff) so the clicked file is visible,
	// the open one included, which stays mounted under the panel.
	if (reviewSession.state.reviewActive) reviewSession.showDiff();
	if (selectedFile?.path === path && selectedFile?.kind === kind) return;

	setStagingSelection({ path, kind });
	if (!repoPath || kind === "conflicted") return;

	await loadSelectedFileDiff(path, kind, undefined, "opened");
}

async function selectCommitIdempotent(oid: string, file?: CommitFileRequest) {
	navigationIntent += 1;
	// A jump or navigation lands on a single commit's diff, so any open compare
	// dissolves — otherwise the compare pane keeps rendering over the target.
	// applySelection starts this read before publishing its comparison, so the
	// reset happens in the same turn as the gesture that requested it.
	if (requestedCompare !== null) comparison.close();

	// Auto-open right pane if collapsed (LAYOUT-01). Review mode has none to open.
	if (rightPaneCollapsed && !reviewMode) {
		onrightpanecollapsedchange(false);
	}

	// Selecting a commit/ref while the review panel is open swaps the center pane to
	// the diff so the user sees what they clicked. showDiff is also what
	// the jump gesture does, so this is consistent (and harmless when review is off).
	if (reviewSession.state.reviewActive) reviewSession.showDiff();

	if (selectedCommitOid === oid && commitDetail?.oid === oid) {
		commitRead = null;
		commitSelectGeneration += 1;
		commitReadAwaits = null;
		requestedCommitOid = oid;
		if (file) await openRequestedCommitFile(file);
		return;
	}

	if (commitRead?.oid === oid) {
		commitRead = { ...commitRead, file };
		await commitRead.landed;
		return;
	}

	requestedCommitOid = oid;
	if (!repoPath) return;

	await startCommitRead(oid, file, "initial");
}

function startCommitRead(
	oid: string,
	file: CommitFileRequest | undefined,
	attempt: "initial" | "retry",
) {
	if (attempt === "initial") commitReadEndedOnce = false;

	const gen = ++commitSelectGeneration;
	const landed = readCommit({ path: repoPath, oid, gen });
	commitRead = { oid, landed, file };

	return landed;
}

// Why the browser could not read the code is nothing a user can act on, so
// the read fails with no reason of its own and says only that it failed.
function commitDetailView() {
	return panels.CommitDetail().catch(() => Promise.reject());
}

// A press whose read lost its connection is read once more, at once while the
// machine is still connected. A server that ends on that read would otherwise be
// connected to and asked again without end, so a second end is reported.
let commitReadEndedOnce = false;

async function readCommit({
	path,
	oid,
	gen,
}: {
	path: string;
	oid: string;
	gen: number;
}) {
	commitReadAwaits = null;
	const isCurrent = () => {
		const file = commitRead?.file;

		return (
			repoViewActive &&
			path === repoPath &&
			gen === commitSelectGeneration &&
			(file?.kind !== "review" || reviewJumpActive(file.thread))
		);
	};
	try {
		const [revision, view] = await Promise.all([
			readCommitDetails({ path, oid }),
			commitDetailView(),
		]);
		const { files } = revision;
		if (!isCurrent()) return;

		const target =
			commitRead?.file !== undefined || diffInViewPath === null
				? null
				: resolveDiffTarget(diffInViewPath, files, treeViewEnabled);
		const opened =
			target?.kind === "file"
				? await readCommitFileAhead(path, oid, target.path)
				: null;
		if (!isCurrent()) return;

		setStagingSelection(null);
		commitDiff.close();
		commitEmpty = false;
		selectedCommitOid = oid;
		historyDetails.show(revision);
		CommitDetailView = view.default;
		if (target?.kind === "file" && opened) {
			commitDiff.remember({ source: oid, path: target.path }, opened);
		}

		const file = commitRead?.file;
		commitRead = null;
		if (file) {
			await openRequestedCommitFile(file);
		} else if (target !== null && diffInViewPath !== null) {
			if (target.kind === "file") {
				await selectCommitFileIdempotent(target.path);
			} else {
				commitEmpty = true;
			}
		}
	} catch (error) {
		if (!isCurrent()) return;

		const ended = isTrunkError(error) && error.code === "connection_ended";
		if (failedForNoConnection(error) && !(ended && commitReadEndedOnce)) {
			commitReadEndedOnce ||= ended;
			commitReadAwaits = machineOf(path);
			return;
		}

		reportErrorToast(error, "Could not load commit details");
		cancelPendingCommitSelection();
	}
}

function readPressedCommitAgain() {
	commitReadAwaits = null;
	if (!commitRead || !repoPath) return;

	void startCommitRead(commitRead.oid, commitRead.file, "retry");
}

/** Reads the diff a pager step will open before the step publishes the new
 *  commit, so the pane goes from one commit's diff to the next and never shows
 *  a loading pane between them. A failed read yields null: the open after the
 *  publish reads the file again and reports that failure. */
async function readCommitFileAhead(
	repo: string,
	oid: string,
	filePath: string,
): Promise<LoadedDiff | null> {
	const options = buildDiffOptions();
	try {
		const [diff] = await requestCommitFileDiff({
			repository: repo,
			source: oid,
			path: filePath,
			options,
		});

		return { diff, options };
	} catch {
		return null;
	}
}

function handleCompareClose() {
	navigationIntent += 1;
	comparison.close();
}

function applyCompare(pair: ComparePair | null) {
	if (pair === requestedCompare) return;

	navigationIntent += 1;
	if (pair === null) {
		comparison.close();
		return;
	}

	if (rightPaneCollapsed) onrightpanecollapsedchange(false);

	return comparison.select(pair);
}

async function applySelection(next: SelectionState) {
	let selection: Promise<void> | undefined;
	if (next.selectedOid === null) {
		if (requestedCommitOid !== null) clearCommit();
	} else if (next.selectedOid !== requestedCommitOid) {
		selection = selectCommitIdempotent(next.selectedOid);
	}
	await Promise.all([selection, applyCompare(next.compare)]);
}

async function handleCompareCommits(baseOid: string, targetOid: string) {
	await applySelection({
		selectedOid: baseOid,
		compare: { baseOid, targetOid, picked: [baseOid, targetOid] },
	});
}

// A merge compared with a later parent stays the selected commit, so closing
// the comparison returns to the merge.
async function handleCompareParent(mergeOid: string, parentOid: string) {
	await applySelection({
		selectedOid: mergeOid,
		compare: {
			baseOid: parentOid,
			targetOid: mergeOid,
			picked: [mergeOid, parentOid],
		},
	});
}

function firstParentOfLoaded(oid: string): string | null {
	return graphDisplayItems.find((c) => c.oid === oid)?.parent_oids[0] ?? null;
}

function handleCompareSwap() {
	navigationIntent += 1;

	return comparison.swap(requestedCommitOid);
}

function handleCompareFileSelect(path: string) {
	navigationIntent += 1;

	return compareDiff.open(path, buildDiffOptions());
}

// Graph clicks: a plain click selects the commit, the selected one included,
// and dissolves any compare; cmd/shift route through the compare state
// machine.
async function handleCommitSelect(oid: string, mods?: SelectModifiers) {
	const current: SelectionState = {
		selectedOid: requestedCommitOid,
		compare: requestedCompare,
	};
	if (mods?.compare) {
		await applySelection(cmdClick(current, oid));
		return;
	}

	if (mods?.range) {
		const order = graphDisplayItems
			.filter((c) => c.oid !== "__wip__")
			.map((c) => c.oid);
		await applySelection(shiftClick(current, oid, order, firstParentOfLoaded));
		return;
	}

	if (requestedCompare !== null) {
		await applySelection(plainClick(current, oid));
		return;
	}

	await selectCommitIdempotent(oid);
}

/** Navigate to a commit from the detail-pane pager or topology chips: select it
 * and center the graph on it. Mirrors the tail of handleRefNavigate. */
async function navigateToCommit(oid: string) {
	const selection = selectCommitIdempotent(oid);
	const isCurrent = snapshotNavigationIntent();

	await selection;
	if (!isCurrent() || requestedCommitOid !== oid || selectedCommitOid !== oid)
		return;

	await commitGraphRef?.scrollToOid(oid, isCurrent);
}

/** Resolve a ref name or OID to a commit OID, select it, and scroll the graph to it (GRAPH-03). */
async function handleRefNavigate(refNameOrOid: string) {
	if (!repoPath) return;

	cancelPendingCommitSelection();
	const isCurrent = snapshotNavigationIntent();
	const path = repoPath;
	let oid: string;

	// If it looks like a full git OID (40 hex chars), use directly (stash case)
	if (/^[0-9a-f]{40}$/i.test(refNameOrOid)) {
		oid = refNameOrOid;
	} else {
		// Resolve ref name to OID via backend
		try {
			oid = await safeInvoke<string>("resolve_ref", {
				path,
				refName: refNameOrOid,
			});
		} catch {
			return; // ref not found -- ignore silently
		}
	}

	if (!isCurrent()) return;

	await navigateToCommit(oid);
}

async function reloadCommitFile(path: string, options: DiffRequestOptions) {
	await span("diff.openCommitFile", async (observation) => {
		observation.attr("path", path);
		const loaded = await commitDiff.reload(path, options);
		if (!loaded) return;

		let lines = 0;
		for (const hunk of loaded.diff?.hunks ?? []) lines += hunk.lines.length;

		observation.attr("lines", lines);
		observation.attr("fullFile", String(options.showFullFile));
	});
}

async function selectCommitFileIdempotent(path: string) {
	if (selectedCurrentFile !== null) closeCurrentFile();

	commitEmpty = false;
	diffInViewPath = path;
	if (selectedCommitFile === path) return;

	// Close the review panel (swap to diff) so the clicked file is visible.
	if (reviewSession.state.reviewActive) reviewSession.showDiff();

	const options = buildDiffOptions();
	if (commitDiff.reuse(path, options)) return;

	await reloadCommitFile(path, options);
}

async function handleCommitFileSelect(path: string) {
	cancelPendingCommitSelection();
	await selectCommitFileIdempotent(path);
}

async function readSelectedFileDiff(): Promise<void> {
	const load = pendingSelectedDiff;
	if (!load) return;
	const repo = repoPath;
	try {
		const reloadOptions = load.options;
		const result = await requestStagingFileDiff(
			repo,
			load.kind,
			load.path,
			reloadOptions,
		);
		if (
			!repoViewActive ||
			repo !== repoPath ||
			load.generation !== selectGeneration ||
			selectedFile?.path !== load.path ||
			selectedFile.kind !== load.kind
		)
			return;
		// A fresh array, even of identical data, resets the pane's selection and
		// folds. Every index write re-reads the open file, so only a real change
		// may replace it.
		if (!sameData(stagingDiffFiles, result)) stagingDiffFiles = result;
		stagingDiffMode = load.mode;
		stagingDiffError = null;
	} catch (error) {
		if (
			!repoViewActive ||
			repo !== repoPath ||
			load.generation !== selectGeneration ||
			selectedFile?.path !== load.path ||
			selectedFile.kind !== load.kind
		)
			return;
		if (load.cause === "repository changed" && failedForNoConnection(error))
			return;

		if (load.cause === "opened") reportErrorToast(error, "Failed to load diff");
		stagingDiffError = loadErrorMessage(error);
	} finally {
		if (repoViewActive && load.generation === selectGeneration) {
			stagingDiffLoading = false;
		}
	}
}

function prepareSelectedFileDiff(
	path: string,
	kind: "unstaged" | "staged",
	options: DiffRequestOptions | undefined,
	cause: ReadCause,
): void {
	if (cause !== "repository changed") selectGeneration += 1;
	const requestOptions = options ?? buildDiffOptions();
	pendingSelectedDiff = {
		path,
		kind,
		options: requestOptions,
		generation: selectGeneration,
		cause,
		mode: modeFor(requestOptions),
	};
	stagingDiffLoading = true;
	if (cause !== "repository changed") stagingDiffError = null;
}

async function loadSelectedFileDiff(
	path: string,
	kind: "unstaged" | "staged",
	options: DiffRequestOptions | undefined,
	cause: ReadCause,
): Promise<void> {
	prepareSelectedFileDiff(path, kind, options, cause);
	await selectedDiffRefresh.run();
}

async function refetchFileDiff(
	path: string,
	kind: "unstaged" | "staged" | "conflicted",
	options?: DiffRequestOptions,
): Promise<void> {
	if (!repoPath || kind === "conflicted") return;
	await loadSelectedFileDiff(path, kind, options, "reloaded");
}

function handleTreeViewToggle() {
	void changeTreeViewEnabled(!treeViewEnabled).catch(() => {
		showToast("Could not save the file view setting", "error");
	});
}

// Load initial data
$effect(() => {
	void repoPath;
	void dirtyCountsRefresh.run();
});

// Rehydrate the persisted WIP commit draft once, before the first StagingPanel
// mount. The StagingPanel render is gated on `draftLoaded` (below), since text
// typed into a form mounted before this resolves would be replaced by the load.
let commitRecoveryError = $state<string | null>(null);
const commitRecovery = getCommitDraft(untrack(() => repoPath))
	.then((d) => {
		if (d) {
			commitFormSession.draftSubject = d.subject;
			commitFormSession.draftBody = d.body;
		}
		draftLoaded = true;
	})
	.catch((error) => {
		commitRecoveryError = errorMessage(
			error,
			"Could not restore the saved commit draft",
		);
		reportErrorToast(error, "Could not restore the saved commit draft");
	});

const commitDraftTimer = createOwnedTimer();
let unsavedDraft: CommitDraft | null = null;
let initialDraftEffect = true;
$effect(() => {
	const subject = commitFormSession.draftSubject;
	const body = commitFormSession.draftBody;
	if (!draftLoaded) return;
	if (initialDraftEffect) {
		initialDraftEffect = false;
		return;
	}

	commitDraftTimer.cancel();
	unsavedDraft = null;
	if (subject === "" && body === "") {
		void clearCommitDraft(repoPath).catch((error) =>
			reportErrorToast(error, "Could not save commit draft"),
		);
		return;
	}
	unsavedDraft = { subject, body };
	commitDraftTimer.arm(saveUnsavedDraft, 400);
});

function saveUnsavedDraft() {
	const draft = unsavedDraft;
	unsavedDraft = null;
	if (draft === null) return;

	void setCommitDraft(repoPath, draft).catch((error) =>
		reportErrorToast(error, "Could not save commit draft"),
	);
}

onDestroy(saveUnsavedDraft);

let reviewRecoveryLoaded = $state(false);
let reviewRecoveryError = $state<string | null>(null);
const reviewRecovery = getReviewUpdateSnapshot(untrack(() => repoPath))
	.then(async (saved) => {
		if (!saved || !repoViewActive) return;
		const persisted = await getDraft(repoPath);
		const expected = saved.captured.anchor;
		const actual = persisted?.anchor;
		if (
			!persisted ||
			persisted.text !== saved.text ||
			persisted.whole_file !== (saved.captured.wholeFile === true) ||
			!actual ||
			actual.commit_oid !== expected.commit_oid ||
			actual.file_path !== expected.file_path ||
			actual.source !== expected.source ||
			actual.side !== expected.side ||
			actual.start_line !== expected.start_line ||
			actual.end_line !== expected.end_line
		)
			throw new Error(
				"The saved update draft differs from the current draft. Both have been retained for recovery.",
			);
		await reviewComments.refresh();
		if (reviewComments.activeReviewId !== saved.reviewId)
			throw new Error(
				"Switch back to the draft's original review and reopen this tab to recover it. The draft has been retained.",
			);
		const target = saved.target;
		if (target.context !== "normal" || !target.filePath)
			throw new Error("The saved comment view cannot be restored.");
		if (target.kind === "commit" && target.commitOid) {
			await selectCommitIdempotent(target.commitOid);
			await selectCommitFileIdempotent(target.filePath);
		} else if (target.kind === "staged" || target.kind === "unstaged") {
			await handleFileSelect(target.filePath, target.kind);
		} else {
			await openCurrentFile(target.filePath);
		}
		if (!repoViewActive) return;
		await restoreReviewUpdateComposer(reviewEditors, saved);
		await tick();
		if (
			diffComposerSession !== reviewEditors.composer(target, saved.reviewId) ||
			!showDiff ||
			currentSourceError
		)
			throw new Error(
				"The saved comment view could not open. The draft has been retained for recovery.",
			);
		await clearReviewUpdateSnapshot(repoPath);
	})
	.catch((error) => {
		reviewRecoveryError = errorMessage(
			error,
			"Could not restore the saved comment draft",
		);
		reportErrorToast(error, "Could not restore the saved comment draft");
	})
	.finally(() => {
		reviewRecoveryLoaded = true;
	});

void Promise.all([commitRecovery, reviewRecovery]).then(() => {
	if (repoViewActive)
		onrecoveryready?.(commitRecoveryError ?? reviewRecoveryError);
});

registerUpdateParticipant({
	capture: () => {
		const draft = {
			subject: commitFormSession.draftSubject,
			body: commitFormSession.draftBody,
		};
		const review = reviewEditors.captureUpdate();
		const path = repoPath;
		return {
			generation: JSON.stringify([
				path,
				draft,
				review.generation,
				draftLoaded,
				reviewRecoveryLoaded,
			]),
			blocker:
				commitRecoveryError ??
				(!draftLoaded || !reviewRecoveryLoaded
					? "Wait for saved drafts to finish loading before restarting."
					: (reviewRecoveryError ??
						review.blocker ??
						mergeDraftBlocker(mergePicks, path, "restarting"))),
			flush: async (permit) => {
				commitDraftTimer.cancel();
				unsavedDraft = null;
				await flushCommitDraftForUpdate(path, draft, permit);
				await flushReviewComposerForUpdate(path, review.composer, permit);
			},
			discard: () => clearReviewUpdateSnapshot(path),
		};
	},
});

function newestGraphRevision(
	current: number | undefined,
	received: number,
): number {
	return Math.max(current ?? 0, received);
}

// Ref publications wait for activation; local changes refresh worktree readers
// immediately. File-specific diffs exclude writes to unrelated paths (TRUNK-232).
$effect(() => {
	const path = repoPath;
	return subscribeToRepoChanges(path, {
		includeRefs: true,
		listenerSettled() {
			repoListenerSettled = true;
		},
		invalidate(event) {
			const changed = event.paths;
			refreshImmediately = event.command_completed ?? false;
			const notify = (task: CoalescedTask) => requestRepoChange(task, event);
			if (event.server_replaced) {
				cachedGraphRevision = undefined;
				pendingRefsRevision = undefined;
				commitGraphRef?.forgetRevision();
			}
			if (event.refs_only && event.graph_revision !== undefined) {
				pendingRefsRevision = newestGraphRevision(
					pendingRefsRevision,
					event.graph_revision,
				);
				return;
			}
			if (event.graph_revision !== undefined) {
				cachedGraphRevision = newestGraphRevision(
					cachedGraphRevision,
					event.graph_revision,
				);
				refreshSignal += 1;
				worktreeRefreshSignal += 1;
				sidebarRefreshSignal += 1;
			} else notify(repoNotification);
			notify(dirtyCountsRefresh);
			if (!concernsOpenFiles(changed)) return;

			notify(displayedDiffNotification);

			const selected = selectedFile;
			if (selected && selected.kind !== "conflicted") {
				prepareSelectedFileDiff(
					selected.path,
					selected.kind,
					undefined,
					"repository changed",
				);
				notify(selectedDiffRefresh);
			}
			const currentFile = selectedCurrentFile;
			if (currentFile !== null) {
				prepareCurrentFileRead(currentFile, "repository changed");
				notify(currentFileRefresh);
			}
		},
	});
});

$effect(() => {
	if (!tabActive || pendingRefsRevision === undefined) return;
	const revision = pendingRefsRevision;
	untrack(() => {
		cachedGraphRevision = newestGraphRevision(cachedGraphRevision, revision);
		pendingRefsRevision = undefined;
		sidebarRefreshSignal += 1;
	});
});

// Escape key handler for closing diffs
$effect(() => {
	function handleKeydown(e: KeyboardEvent) {
		if (isUpdateFrozen()) return;
		// Visited RepoViews stay mounted, so this window listener fires in
		// hidden tabs too — only the active tab may act on Escape.
		if (!tabActive) return;
		if (e.key !== "Escape") return;
		// The diff's own Escape, which clears a line selection, has already run.
		if (e.defaultPrevented || keyInDialog(e)) return;
		// An Escape typed into a field, the merge output included, is the field's.
		if (focusInEditable(document.activeElement)) return;
		// A file's history, and a version of the file it lays over the code, end
		// in one step on the code the reader opened the history from.
		if (historyListed || versionShown) {
			e.preventDefault();
			fileHistory.close();
			return;
		}
		// The diff or merge editor under the review panel is the one ending the
		// review returns to, so an Escape on the panel leaves it.
		if (reviewPanelShown) return;

		// The plan the rebase editor holds is lost when it closes, so Escape only
		// closes the diff open over it.
		if (showRebaseEditor) {
			if (rebaseDiffFile !== null) {
				e.preventDefault();
				rebaseDiff.close();
			}
		} else if (showDiff || showMergeEditor) {
			e.preventDefault();
			closeDiff();
		} else if (requestedCompare !== null) {
			e.preventDefault();
			handleCompareClose();
		} else if (requestedCommitOid !== null) {
			e.preventDefault();
			clearCommit();
		}
	}
	window.addEventListener("keydown", handleKeydown);
	return () => window.removeEventListener("keydown", handleKeydown);
});

// Single MessageEditor instance hosted here. The title is a $props on
// MessageEditor set BEFORE open(), so we flip a reactive $state var per
// operation: "Merge commit message" for merge, "Revert commit message" for revert.
let messageEditorRef = $state<MessageEditor | null>(null);
let editorTitle = $state("Merge commit message");
async function handleOpenMessageEditor(
	defaultValue: string,
	title: string,
): Promise<string | null> {
	editorTitle = title;
	return (await messageEditorRef?.open(defaultValue)) ?? null;
}

function rebaseOnto(todo: RebaseTodo): RebaseBase {
	if (todo.base_oid === null) return { kind: "root" };
	if (todo.base_branch) return { kind: "branch", name: todo.base_branch };
	return { kind: "commit", oid: todo.base_oid };
}

async function handleOpenRebaseEditor(target: RebasePreviewTarget) {
	if (!repoPath || !repoViewActive) return;
	const path = repoPath;
	const seq = ++rebaseOpenSeq;
	const isCurrent = () =>
		repoViewActive && path === repoPath && seq === rebaseOpenSeq;
	try {
		const todo = await safeInvoke<RebaseTodo>("get_rebase_todo", {
			path,
			target,
		});
		if (!isCurrent()) return;

		const branchName = todo.source.ref_name.replace(/^refs\/heads\//, "");
		if (todo.items.length === 0) {
			showToast(
				`Every commit on ${branchName} is already on that branch, so there is nothing to rebase.`,
				"success",
			);
			return;
		}

		clearRebaseFocus();
		fileHistory.close();
		rebasePreview = { todo, base: rebaseOnto(todo), branchName };
	} catch (e) {
		if (isCurrent()) reportErrorToast(e, "Failed to load commits for rebase");
	}
}

function handleRebaseEditorClose() {
	rebaseOpenSeq++;
	rebasePreview = null;
	clearRebaseFocus();
	fileHistory.close();
}

function clearRebaseFocus() {
	rebaseFocusLoadSeq++;
	rebaseFocus.show(null);
	rebaseDiff.reset();
}

function handleRebaseDiffClose() {
	rebaseDiff.close();
}

function handleRebaseDetailClose() {
	rebaseDetailDismissed = true;
}

async function handleRebaseFocusChange(oid: string) {
	if (!repoPath) return;

	const loadSeq = ++rebaseFocusLoadSeq;
	if (untrack(() => rebaseFocusedOid) === oid) {
		rebaseDetailDismissed = false;
		return;
	}

	const requestIsCurrent = () => loadSeq === rebaseFocusLoadSeq;
	rebaseDiff.close();
	try {
		const loaded = await readCommitDetails({ path: repoPath, oid });
		if (!requestIsCurrent()) return;

		rebaseFocus.show(loaded);
		rebaseDetailDismissed = false;

		void rebaseDiff.reconcile(buildDiffOptions());
	} catch {
		if (!requestIsCurrent()) return;

		rebaseFocus.show(null);
		// A file picked while these loaded has no commit left to be read against.
		rebaseDiff.close();
	}
}

function loadRebaseFullFileForComment(filePath: string) {
	return rebaseDiff.fullFile(filePath, buildDiffOptions());
}

function handleRebaseFileSelect(path: string) {
	return rebaseDiff.open(path, buildDiffOptions());
}

// Closing a comparison or rebase reveals the file underneath without another
// selection, so that file needs the new options too.
function reloadOpenDiffs(options: DiffRequestOptions) {
	for (const diff of [compareDiff, commitDiff, rebaseDiff]) {
		if (diff.path) void diff.reload(diff.path, options);
	}

	if (selectedFile) {
		void refetchFileDiff(selectedFile.path, selectedFile.kind, options);
	}
}

// The content mode and the diff settings are shared by every tab, so a change
// made in any tab reloads the diff each mounted tab shows, hidden ones too.
let observedOptions = untrack(buildDiffOptions);
$effect(() => {
	const options = buildDiffOptions();
	if (sameData(options, observedOptions)) return;
	observedOptions = options;
	reloadOpenDiffs(options);
});

/** The pane's Retry, which re-reads whatever the pane is showing. A current-file
 *  view carries no request options, which is why it is not reached through the
 *  options reload above: the shared options have nothing to change about it. */
async function retryVisibleDiff(): Promise<void> {
	const currentFile = shownCurrentFile;
	if (currentFile !== null) {
		prepareCurrentFileRead(currentFile, "reloaded");
		await currentFileRefresh.run();
		return;
	}

	if (shownRevisionDiff?.path) {
		await shownRevisionDiff.reload(shownRevisionDiff.path, buildDiffOptions());
	} else if (selectedFile) {
		await refetchFileDiff(selectedFile.path, selectedFile.kind);
	}
}

async function handleRebaseStart(
	todoItems: {
		oid: string;
		action: string;
		summary: string;
		newMessage: string | null;
	}[],
) {
	const path = repoPath;
	const preview = rebasePreview;
	if (!path || !preview || !repoViewActive) return;
	const isCurrent = () =>
		repoViewActive && path === repoPath && preview === rebasePreview;
	try {
		const result = await safeInvoke<{ kind: "completed" | "stopped" }>(
			"start_interactive_rebase",
			{
				path,
				source: preview.todo.source,
				baseOid: preview.todo.base_oid,
				todoItems,
			},
		);
		if (!isCurrent()) return;
		handleRebaseEditorClose();
		// The rebase rewrites the commits a selection or an open diff names.
		setStagingSelection(null);
		clearCommit();
		if (result.kind === "stopped") {
			showToast("Rebase stopped. Resolve it in the staging panel", "error");
		}
	} catch (e) {
		if (!isCurrent()) return;
		if (isTrunkError(e) && e.code === "rebase_todo_stale") {
			handleRebaseEditorClose();
		}
		reportErrorToast(e, "Rebase failed");
	}
}
</script>

<div
	class="flex-1 overflow-hidden flex flex-col"
	bind:this={repoRoot}
	{@attach inertWhile(!tabActive)}
>
	{#if tabActive && historyPath !== null}
		{@const path = historyPath}
		{#key path}
			<PathHistory
				{repoPath}
				filePath={path}
				onselect={(oid) => openHistoryCommit(oid, path)}
				onclose={() => (historyPath = null)}
			/>
		{/key}
	{/if}
	<MachineBand {repoPath} />
	<PushRecoveryPrompt {repoPath} {remoteState} {refreshSignal} />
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
					onrefreshed={handleRefresh}
					onvisibilitychanged={(graph) => commitGraphRef?.showGraph(graph)}
					onvisibilityresolved={() => {
						refVisibilityResolved = true;
					}}
					{repoListenerSettled}
					loadedRows={() => commitGraphRef?.loadedRows() ?? 0}
					onrefnavigate={handleRefNavigate}
					refreshSignal={sidebarRefreshSignal}
					{refreshImmediately}
					workingTreeDirty={wipCount > 0}
					onopenrebaseeditor={handleOpenRebaseEditor}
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
					<FileHistoryPanel visit={fileHistory} onshowcommit={showInGraph} />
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
				<HistoryReturn visit={fileHistory} />
				<div class="flex-1 min-h-0 overflow-hidden relative">
					<div
						class="absolute inset-0"
						class:invisible={versionShown}
						{@attach inertWhile(versionShown)}
					>
						{#if reviewMode}
							<!-- Review panel claims the center pane. When the user selects a
		             commit/file/ref (or jumps from a comment), rightPaneMode flips to 'diff' and
		             the SAME full DiffPanel below renders — with the correct per-source diffKind
		             and the complete handler set — rather than a separate stripped mount. The old
		             diffKind="commit" clone here rendered every review diff (including dirty files
		             reached via the panel→diff swap) as a commit diff, which dropped the staging
		             buttons and mis-resolved comment anchors. The panel stays
		             mounted, hidden, while that diff shows, so closing the diff returns to the
		             thread the jump left from rather than to the top of a fresh panel. Wrapper uses
		             height:100% (not flex:1) so the ReviewPanel scroll body has a constrained
		             height — its parent .flex-1 is a flex *child*. -->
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
											onJump={handleReviewJump}
											onHistory={(thread) => void pressThreadHistory(thread)}
											onJumpToCommit={handleReviewJumpToCommit}
											oncommentonfile={() => void openFileFinder("comment")}
											onopenfile={openCurrentFile}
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
											unlistedDraft={unlistedDrafts.includes(
												conflictedFile.path,
											)}
											onclose={closeDiff}
											onresolved={handleFileResolved}
											picks={mergePicks}
										/>
									{/snippet}
								</LazyView>
							</div>
						{:else if showDiff}
							<!-- Single DiffPanel mount, shared by normal and review mode. In review mode
		             rightPaneMode==='diff' routes here; bind:this exposes the
		             jump-to-comment scroll seam, and onclose returns to the review panel.
		             While the review panel holds the pane the diff stays mounted under it,
		             hidden and inert, the way the graph does, so ending the review returns
		             to the line the user left rather than to the top of a fresh mount. -->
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
											{diffPreferences}
											keysActive={tabActive &&
												!showRebaseEditor &&
												!reviewPanelShown &&
												!versionShown}
											fileDiffs={currentDiffFiles}
											commitDetail={selectedCompareFile
												? comparison.details.detail
												: commitDetail}
											compareBaseOid={selectedCompareFile
												? compare?.baseOid
												: undefined}
											selectedPath={selectedCompareFile ?? selectedDiffPath}
											{diffKind}
											emptyCommit={commitEmpty}
											{repoPath}
											takesComments={diffTakesComments({
												compare: selectedCompareFile !== null,
												reviewMode,
												threadsHidden: reviewThreadsHidden,
											})}
											{reviewFilter}
											{viewComments}
											activeReviewId={reviewComments.activeReviewId}
											activeReview={reviewComments.activeReview}
											editorSessionForThread={editorSessionForDiffThread}
											composerSession={diffComposerSession}
											composerTarget={diffComposerTarget}
											refreshToken={diffRefreshToken}
											{contentMode}
											{oncontentmodechange}
											loading={currentSourceLoading}
											payloadStale={currentSourcePayloadStale}
											superseded={currentSourceSuperseded}
											loadError={currentSourceError}
											onloadfullfile={loadFullFileForComment}
											onretry={() => {
												void retryVisibleDiff();
											}}
											onstagingaction={beginStagingAction}
											onclose={reviewSession.state.reviewActive
												? () => {
														closeDiff();
														reviewSession.showPanel();
													}
												: closeDiff}
											backLabel={reviewMode ? "Review" : null}
											onopencredit={(author) =>
												void fileHistory.showLastChange(author)}
											onopenbefore={(author) =>
												void fileHistory.showBeforeChange(author)}
											onfilehistory={toggleShownFileHistory}
											fileHistoryOpen={(shown) =>
												fileHistory.presses({ kind: "file", shown })}
											onlinehistory={pressHistory}
											headCommit={shownHead}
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
								oncommitselect={handleCommitSelect}
								oncomparecommits={handleCompareCommits}
								oncommitnavigate={selectCommitIdempotent}
								{snapshotNavigationIntent}
								oncommitschange={(items, hasMore) => {
									graphDisplayItems = items;
									graphHasMore = hasMore;
								}}
								{wipCount}
								wipMessage={commitFormSession.draftSubject.trim()}
								{wipStats}
								onWipClick={handleWipClick}
								onFocusDraftSummary={focusDraftSummary}
								{draftSummaryFocused}
								refreshSignal={graphRefreshSignal}
								consumedRefreshSignal={consumedGraphRefreshSignal}
								onrefreshconsumed={(generation) => {
									consumedGraphRefreshSignal = Math.max(
										consumedGraphRefreshSignal,
										generation,
									);
								}}
								wipRefreshSignal={worktreeRefreshSignal}
								{cachedGraphRevision}
								{refreshImmediately}
								{selectedCommitOid}
								navigationCommitOid={requestedCommitOid}
								onopenrebaseeditor={handleOpenRebaseEditor}
								onopenmessageeditor={handleOpenMessageEditor}
								tabActive={tabActive && !graphCovered}
								commentCounts={presentation.byCommit}
								commentTallies={presentation.tallyByCommit}
								{reviewComments}
								{compareOids}
								visibilityResolved={refVisibilityResolved}
								{repoListenerSettled}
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
					{#if compare && comparison.details.detail}
						{@const comparisonTarget = comparison.details.detail}
						<LazyView
							load={panels.ComparePanel}
							label="comparison"
							oncancel={handleCompareClose}
						>
							{#snippet children(ComparePanel)}
								<ComparePanel
									base={comparison.details.base}
									{repoPath}
									onhistory={openPathHistory}
									onfilehistory={(file) =>
										pressListedFileHistory(
											{
												before: beforeRev(
													"commit",
													null,
													comparison.details.pair?.baseOid ?? null,
												),
												after: afterRev("commit", comparisonTarget.oid),
											},
											file,
										)}
									target={comparisonTarget}
									fileDiffs={comparison.details.files}
									stat={comparison.details.stat}
									selectedFile={selectedCompareFile}
									onfileselect={handleCompareFileSelect}
									onswap={handleCompareSwap}
									onclose={handleCompareClose}
									{treeViewEnabled}
									ontreeviewtoggle={handleTreeViewToggle}
								/>
							{/snippet}
						</LazyView>
					{:else if loadingCommitOid}
						<CommitDetailLoading
							oid={loadingCommitOid}
							awaiting={commitReadAwaits}
							onclose={clearCommit}
							nav={requestedCommitNav}
							onnavigate={navigateToCommit}
							pagerKeys={tabActive && !reviewMode && !showRebaseEditor}
						/>
					{:else if selectedCommitOid && commitDetail && CommitDetailView}
						<CommitDetailView
							{commitDetail}
							onhistory={openPathHistory}
							onfilehistory={(file) =>
								pressListedFileHistory(
									{
										before: beforeRev(
											"commit",
											commitDetail.parent_oids[0] ?? null,
										),
										after: afterRev("commit", commitDetail.oid),
									},
									file,
								)}
							oncompareparent={(parentOid) =>
								handleCompareParent(commitDetail.oid, parentOid)}
							stat={historyDetails.stat}
							fileDiffs={commitFileDiffs}
							selectedFile={selectedCommitFile}
							onfileselect={handleCommitFileSelect}
							onclose={clearCommit}
							{repoPath}
							{reviewComments}
							{reviewFilter}
							commentCounts={presentation.byFile}
							commentTallies={presentation.tallyByFile}
							activeReviewId={reviewComments.activeReviewId}
							editorSessionForThread={editorSessionForCommitNoteThread}
							{editorDraftFor}
							{treeViewEnabled}
							ontreeviewtoggle={handleTreeViewToggle}
							nav={commitNav}
							navigationNav={requestedCommitNav}
							pagerKeys={tabActive && !reviewMode && !showRebaseEditor}
							onnavigate={navigateToCommit}
						/>
					{:else if draftLoaded}
						{#if unlistedDrafts.length}
							<section
								aria-label="Recover merge drafts"
								class="flex max-h-dropdown-max shrink-0 flex-col items-start gap-1 overflow-auto p-2"
							>
								{#each unlistedDrafts as path (path)}
									<Button
										size="sm"
										onclick={() => handleFileSelect(path, "conflicted")}
										>Recover draft for {path}</Button
									>
								{/each}
							</section>
						{/if}
						<StagingPanel
							{mergePicks}
							bind:this={stagingPanelRef}
							{repoPath}
							currentBranch={headBranch}
							{commitFormSession}
							onfileselect={handleFileSelect}
							ondraftsummaryfocuschange={(focused) =>
								(draftSummaryFocused = focused)}
							onfileadvance={(path, kind) => {
								if (
									selectedFile?.path === path &&
									selectedFile?.kind === kind
								) {
									advanceToNextFile(path, kind);
								}
							}}
							selectedPath={selectedFile?.path ?? null}
							selectedKind={selectedFile?.kind ?? null}
							onstatuschange={handleStatusChange}
							{treeViewEnabled}
							ontreeviewtoggle={handleTreeViewToggle}
							onopenmessageeditor={handleOpenMessageEditor}
							{reviewComments}
							commentCounts={presentation.byFile}
							commentTallies={presentation.tallyByFile}
							onfilehistory={pressFileHistory}
						/>
					{/if}
				</div>
				{#if versionShown && !showRebaseEditor}
					{@render versionCommit()}
				{/if}
			</div>
		</div>
		{#if rebasePreview}
			{@const preview = rebasePreview}
			<section
				aria-label="Interactive rebase"
				class="absolute inset-0 flex overflow-hidden"
			>
				<div class="flex min-w-0 flex-1 flex-col overflow-hidden">
					<div class="relative min-h-0 flex-1 overflow-hidden">
						<div
							class="absolute inset-0"
							class:invisible={versionShown}
							{@attach inertWhile(versionShown)}
						>
							<div
								class="h-full flex-col"
								class:flex={!rebaseDiffFile}
								class:hidden={rebaseDiffFile}
							>
								<LazyView
									{onready}
									active={!rebaseDiffFile}
									load={panels.RebaseEditor}
									label="rebase editor"
									oncancel={handleRebaseEditorClose}
								>
									{#snippet children(RebaseEditor)}
										<RebaseEditor
											bind:this={rebasePlan}
											{repoPath}
											commits={preview.todo.items}
											branchName={preview.branchName}
											base={preview.base}
											onclose={handleRebaseEditorClose}
											onstart={handleRebaseStart}
											onfocuschange={handleRebaseFocusChange}
										/>
									{/snippet}
								</LazyView>
							</div>
							{#if rebaseDiffFile}
								<LazyView
									{onready}
									oncancel={handleRebaseDiffClose}
									load={panels.DiffPanel}
									label="diff"
								>
									{#snippet children(DiffPanel)}
										<DiffPanel
											bind:this={rebaseDiffPanel}
											{diffPreferences}
											keysActive={tabActive && !versionShown}
											fileDiffs={rebaseShownDiff}
											commitDetail={rebaseFocusedCommitDetail}
											selectedPath={rebaseDiffFile}
											diffKind="commit"
											{repoPath}
											takesComments={diffTakesComments({
												compare: false,
												reviewMode: false,
												threadsHidden: reviewThreadsHidden,
											})}
											{reviewFilter}
											viewComments={rebaseViewComments}
											activeReviewId={reviewComments.activeReviewId}
											activeReview={reviewComments.activeReview}
											editorSessionForThread={editorSessionForDiffThread}
											composerSession={diffComposerSession}
											composerTarget={diffComposerTarget}
											{contentMode}
											{oncontentmodechange}
											loading={rebaseDiffLoading}
											payloadStale={rebaseDiffFile !== null &&
												!rebaseDiffError &&
												rebaseDiffMode !== contentMode}
											loadError={rebaseDiffError}
											onloadfullfile={loadRebaseFullFileForComment}
											onretry={() => {
												if (rebaseDiffFile)
													void rebaseDiff.reload(
														rebaseDiffFile,
														buildDiffOptions(),
													);
											}}
											onclose={handleRebaseDiffClose}
											onopencredit={(author) =>
												void fileHistory.showLastChange(author)}
											onopenbefore={(author) =>
												void fileHistory.showBeforeChange(author)}
											onfilehistory={toggleShownFileHistory}
											fileHistoryOpen={(shown) =>
												fileHistory.presses({ kind: "file", shown })}
											onlinehistory={pressHistory}
										/>
									{/snippet}
								</LazyView>
							{/if}
						</div>
						{#if versionShown}
							{@render fileVersion()}
						{/if}
					</div>
					{#if rebaseHistoryBelow}
						{@render historyUnder()}
					{/if}
				</div>
				<Splitter
					variant="pane"
					aria-label="Resize detail pane"
					value={sidePanes.rebaseDetailPane.width}
					min={0}
					max={sidePanes.rebaseDetailPane.max}
					onstep={sidePanes.rebaseDetailPane.step}
					ontoggle={sidePanes.rebaseDetailPane.toggle}
					onmousedown={sidePanes.rebaseDetailPane.startResize}
				/>
				<div
					class="relative shrink-0 overflow-hidden flex flex-col"
					style:width="{sidePanes.rebaseDetailPane.width}px"
					{@attach inertWhile(rightPaneCollapsed)}
				>
					<div
						class="flex min-h-0 flex-1 flex-col overflow-hidden"
						class:invisible={rebaseHistoryBeside}
						{@attach inertWhile(rebaseHistoryBeside)}
					>
						{#if visibleRebaseDetail}
							{@const focusedDetail = visibleRebaseDetail}
							<LazyView
								load={panels.CommitDetail}
								label="commit details"
								oncancel={handleRebaseDetailClose}
							>
								{#snippet children(CommitDetail)}
									<CommitDetail
										commitDetail={focusedDetail}
										stat={rebaseFocus.stat}
										fileDiffs={rebaseFocusedFileDiffs}
										selectedFile={rebaseFocusedFileSelected}
										onfileselect={handleRebaseFileSelect}
										onclose={handleRebaseDetailClose}
										{repoPath}
										{reviewComments}
										{reviewFilter}
										commentCounts={presentation.byFile}
										commentTallies={presentation.tallyByFile}
										activeReviewId={reviewComments.activeReviewId}
										editorSessionForThread={editorSessionForCommitNoteThread}
										{editorDraftFor}
										{treeViewEnabled}
										ontreeviewtoggle={handleTreeViewToggle}
									/>
								{/snippet}
							</LazyView>
						{:else}
							<div
								class="flex items-center justify-center h-full text-text-muted text-body"
							>
								Select a commit to view details
							</div>
						{/if}
					</div>
					{#if rebaseHistoryBeside}
						{@render historyOver()}
					{/if}
				</div>
			</section>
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
					{reviewFilter}
					keysActive={tabActive}
				/>
			{/snippet}
		</LazyView>
	</div>
{/snippet}

<!-- The commit the version on show comes from, over the pane the reader came
     from, which stays mounted under it. -->
{#snippet versionCommit()}
	{@const detail = versionRead.content?.detail}
	{@const listed = fileHistory.changedFiles}
	<div class="absolute inset-0 flex flex-col">
		{#if listed?.status === "failed"}
			<div class="shrink-0 px-3 py-2 shadow-hairline">
				<StatusLine tone="fault">
					Could not list the commit's files: {listed.message}
					{#snippet action()}
						<Button
							size="sm"
							onclick={() => void fileHistory.retryChangedFiles()}
							>Retry</Button
						>
					{/snippet}
				</StatusLine>
			</div>
		{/if}
		{#if detail}
			<LazyView load={panels.CommitDetail} label="version's commit">
				{#snippet children(VersionCommitDetail)}
					<VersionCommitDetail
						commitDetail={detail}
						fileDiffs={versionFiles}
						selectedFile={fileHistory.version?.path ?? null}
						onfileselect={(path) => void fileHistory.showFile(path)}
						onclose={() => void fileHistory.backToDiff()}
						onfilehistory={(file) => void fileHistory.followFile(fileKey(file))}
						{repoPath}
						{reviewComments}
						{reviewFilter}
						commentCounts={presentation.byFile}
						commentTallies={presentation.tallyByFile}
						activeReviewId={reviewComments.activeReviewId}
						editorSessionForThread={editorSessionForCommitNoteThread}
						{editorDraftFor}
						{treeViewEnabled}
						ontreeviewtoggle={handleTreeViewToggle}
						pagerKeys={false}
					/>
				{/snippet}
			</LazyView>
		{/if}
	</div>
{/snippet}

{#snippet historyOver()}
	<div class="absolute inset-0">
		<FileHistoryPanel visit={fileHistory} onshowcommit={showInGraph} />
	</div>
{/snippet}

{#snippet historyUnder()}
	<Splitter
		variant="bar"
		aria-label="Resize file history"
		value={historyHeight}
		min={HISTORY_MIN}
		max={HISTORY_MAX}
		onstep={(delta) => resizeHistory(historyHeight - delta)}
		onmousedown={startHistoryResize}
	/>
	<div class="shrink-0 overflow-hidden" style:height="{historyHeight}px">
		<FileHistoryPanel visit={fileHistory} onshowcommit={showInGraph} />
	</div>
{/snippet}

{#if finder && finderShown}
	{@const purpose = finder.purpose}
	<FileFinder
		files={finder.files}
		commentCounts={presentation.byCurrentFile}
		commentTallies={presentation.tallyByCurrentFile}
		{purpose}
		onselect={(path) => openFoundFile(path, purpose)}
		onclose={closeFileFinder}
	/>
{/if}

<!-- Single MessageEditor host. Renders nothing until open() is called;
     the threaded onopenmessageeditor callback drives merge/revert message edits. -->
<MessageEditor bind:this={messageEditorRef} title={editorTitle} />
