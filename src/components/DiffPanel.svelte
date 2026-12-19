<script module lang="ts">
export type StagingAction = "stage" | "unstage" | "discard";
export type StagingSide = "unstaged" | "staged";

interface StagingActionCompletion {
	isCurrent(): boolean;
	complete(emptiedBy?: StagingAction): Promise<void>;
}
</script>

<script lang="ts">
import { flushSync, onDestroy, type Snippet, untrack } from "svelte";
import { BlameColumn } from "../lib/blame-column.svelte.js";
import { showBlameOptionsMenu } from "../lib/blame-options.js";
import {
	charactersHistoryOf,
	type DiffSides,
	type Layers,
	type LineSide,
	lineHistoryOf,
	spanHistoryOf,
} from "../lib/blame-target.js";
import { showBlockSourceMenu } from "../lib/block-source-menu.js";
import type { TextRange } from "../lib/character-history.js";
import type { PanelDiffKind } from "../lib/comment-matching.js";
import { ask } from "../lib/dialog.js";
import {
	buildDiffAnchor,
	hunkSelectableIndices,
	resolveSide,
	sourceLineRange,
} from "../lib/diff-anchor.js";
import type { DiffNav } from "../lib/diff-nav.js";
import type { DiffPreferences } from "../lib/diff-preferences.svelte.js";
import type { ComposerPlacement, DiffComposer } from "../lib/diff-rows.js";
import { isChange, splitSide, takesNewComment } from "../lib/diff-utils.js";
import { reportErrorToast } from "../lib/error-report.js";
import type { HistoryScope } from "../lib/file-history.js";
import { displayPath, fileKey } from "../lib/file-status.js";
import { findScope } from "../lib/find-scope.js";
import {
	buildFullFileAnchor,
	fileSelectableIndices,
} from "../lib/full-file-anchor.js";
import { HunkContext } from "../lib/hunk-context.svelte.js";
import { isTrunkError, safeInvoke } from "../lib/invoke.js";
import { focusInEditable, keyChord } from "../lib/keyboard.js";
import {
	GitLineAuthors,
	type IgnoreLists,
	type LineAuthor,
	type LocalCommits,
	LocalLineAuthors,
	SNAPSHOT_CHANGE,
	type UncommittedChange,
} from "../lib/line-author.js";
import { LineCredit } from "../lib/line-credit.svelte.js";
import { stagedChangeOf, unstagedChangeOf } from "../lib/local-changes.js";
import {
	DISCARD,
	machineConnections,
	reportWriteFailure,
	STAGING,
	UNSTAGING,
} from "../lib/machine-connections.svelte.js";
import { type BlockSource, isMarkdownPath } from "../lib/markdown.js";
import { afterRev, beforeRev } from "../lib/rev-spec.js";
import {
	askToDiscardComment,
	deleteDraft,
} from "../lib/review-comment-actions.js";
import {
	createReviewComposerSession,
	type ReviewComposerSession,
	type ReviewComposerTarget,
	reviewComposerTargetsEqual,
	type ThreadEditorSession,
} from "../lib/review-editors.svelte.js";
import { tallyBadgeThreads } from "../lib/review-filter.js";
import { sameData } from "../lib/same-data.js";
import { ThreadFolds } from "../lib/thread-folds.svelte.js";
import { showToast } from "../lib/toast.svelte.js";
import type {
	CommitDetail,
	ContentMode,
	DiffLine,
	DiffRequestOptions,
	DiffStatus,
	FileDiff,
	LayoutMode,
	LineActionOutcome,
	RenderMode,
	Review,
	ReviewFilter,
	ShownHunk,
	Side,
	Thread,
} from "../lib/types.js";
import CommentComposer from "./diff/CommentComposer.svelte";
import CreditLink from "./diff/CreditLink.svelte";
import DiffFind from "./diff/DiffFind.svelte";
import DiffToolbar, { type FollowFile } from "./diff/DiffToolbar.svelte";
import DiffViewer from "./diff/DiffViewer.svelte";
import type FullFileView from "./diff/FullFileView.svelte";
import type RenderedDiff from "./diff/RenderedDiff.svelte";

interface Props {
	fileDiffs: FileDiff[];
	commitDetail: CommitDetail | null;
	// Set only for a compare selection; overrides commitDetail's parent as the
	// rendered view's before-side rev so it matches the rev the file list's
	// rename pairing was computed against (TRUNK-163).
	compareBaseOid?: string | null;
	selectedPath?: string | null;
	/** The line of the file's new side another file or commit opens at, in
	 *  place of its top. */
	openAtLine?: number | null;
	onclose: () => void;
	/** Names the view the diff covers, where closing it returns to. */
	backLabel?: string | null;
	/** Drawn between the toolbar and the code, as the commit a version of a
	 *  file comes from is. */
	lead?: Snippet;
	diffKind?: PanelDiffKind;
	repoPath?: string;
	onstagingaction?: (
		filePath: string,
		side: StagingSide,
	) => StagingActionCompletion;
	diffPreferences: DiffPreferences;
	contentMode: ContentMode;
	oncontentmodechange: (mode: ContentMode) => void;
	loading?: boolean;
	/** The payload on screen answers a different content mode than the one asked
	 *  for, so the viewer hides it rather than keeping it up through the fetch. */
	payloadStale?: boolean;
	/** The window has come to speak of another commit than the one this panel
	 *  shows, so the viewer hides whatever it holds until that commit arrives. */
	superseded?: boolean;
	loadError?: string | null;
	onretry?: () => void;
	onloadfullfile?: (filePath: string) => Promise<FileDiff | null>;
	takesComments: boolean;
	reviewFilter: ReviewFilter;
	activeReviewId?: string | null;
	/** The review a new comment lands in; null when submitting starts one. */
	/** The active review's id and title, for the composer to name. */
	activeReview?: Pick<Review, "id" | "title" | "pending_count"> | null;
	viewComments?: Thread[];
	editorSessionForThread?: (thread: Thread) => ThreadEditorSession;
	composerSession?: ReviewComposerSession;
	composerTarget?: ReviewComposerTarget;
	refreshToken?: number;
	emptyCommit?: boolean;
	/** Whether this panel's tab is on screen. Visited tabs stay mounted, so a
	 *  hidden panel's window keys would act on a diff the user cannot see. */
	keysActive?: boolean;
	/** Shows the change that last touched a credited line, at that line, in its
	 *  file's history. Without it the diff credits no line. */
	onopencredit?: (author: LineAuthor) => void;
	/** Shows the file as it stood just before the change that last touched a
	 *  credited line. Without it the credit offers no way there. */
	onopenbefore?: (author: LineAuthor) => void;
	/** Opens the shown file's history from the revision shown back, or closes
	 *  it while it is open. Without it the toolbar offers no history. */
	onfilehistory?: () => void;
	/** Whether the history open is the shown file's. */
	fileHistoryOpen?: boolean;
	/** Lists the history of the file shown in place of the one listed. */
	followFile?: FollowFile | null;
	/** Lists the commits that changed a run of lines, from a revision the diff
	 *  shows. Without it the selection offers no history. */
	onlinehistory?: (scope: HistoryScope) => void;
	/** The commit HEAD names, from which a staged or unstaged line HEAD holds
	 *  lists its history. Without it those lines offer none. */
	headCommit?: string | null;
	/** The commits a review keeps uncommitted work in, whose lines read as
	 *  uncommitted rather than as their author's. */
	reviewSnapshots?: ReadonlySet<string>;
}

let {
	fileDiffs: sourceFiles,
	commitDetail,
	compareBaseOid,
	selectedPath: selectedKey = null,
	openAtLine = null,
	onclose,
	backLabel = null,
	lead,
	diffKind = "commit",
	repoPath = "",
	onstagingaction,
	diffPreferences,
	contentMode,
	oncontentmodechange,
	loading = false,
	payloadStale = false,
	superseded = false,
	loadError = null,
	onretry,
	onloadfullfile,
	takesComments: reviewAllowsComments,
	reviewFilter,
	activeReviewId = null,
	activeReview = null,
	viewComments = [],
	editorSessionForThread,
	composerSession,
	composerTarget,
	refreshToken = 0,
	keysActive = true,
	emptyCommit = false,
	onopencredit,
	onopenbefore,
	onfilehistory,
	fileHistoryOpen = false,
	followFile = null,
	onlinehistory,
	headCommit = null,
	reviewSnapshots = new Set(),
}: Props = $props();
const connections = machineConnections();
const context = $derived.by((): HunkContext | undefined => {
	const file = selectedFile;
	const read = onloadfullfile;
	if (
		!file ||
		!read ||
		byteEscapedPath ||
		contentMode !== "hunk" ||
		file.is_binary
	)
		return;

	const owner = new HunkContext(file, read, (index, by) => {
		if (context !== owner || selectedHunkKey !== `${file.path}-${index}`)
			return;

		stopDrag();
		selectedLineIndices = new Set(
			Array.from(selectedLineIndices, (i) => i + by).filter((i) => i >= 0),
		);
		if (lastClickedIndex !== null)
			lastClickedIndex =
				lastClickedIndex + by < 0 ? null : lastClickedIndex + by;
	});
	return owner;
});
const fileDiffs = $derived.by(() => {
	if (!context) return sourceFiles;

	const expanded = context.expanded;
	return expanded === context.file
		? sourceFiles
		: sourceFiles.map((file) => (file === context?.file ? expanded : file));
});

/** The write each staging action sends, as the band names it when its
 *  connection ends before it is answered. */
const WRITES = { stage: STAGING, unstage: UNSTAGING, discard: DISCARD };

let hunkOperationInFlight = $state(false);

let panel: HTMLDivElement;
let find = $state<DiffFind | null>(null);

function focusDiff() {
	panel
		.querySelector<HTMLElement>(".exact-virtual-viewport")
		?.focus({ preventScroll: true });
}

export function openFind() {
	find?.openFind();
}

let diffNav = $state<DiffNav | null>(null);
let renderedView = $state<RenderedDiff | null>(null);

// One fold state for as long as the diff stays open, so a thread the reader
// folded, or a jump opened, stays that way across layouts, content modes and
// files, and under the no-changes note, which has no view of its own.
const folds = new ThreadFolds();

// A selection names lines by their index in the diff it was made on, so each part
// of it starts over when the diff reloads or leaves its expanded view.
// An effect clearing it would run
// only after everything derived from it had read the old indices against the new
// diff, past the end of a hunk that shrank.
let selectedHunkKey = $derived.by((): string | null => {
	sourceFiles;
	context;
	return null;
});
let selectedLineIndices = $derived.by((): Set<number> => {
	sourceFiles;
	context;
	return new Set();
});
let lastClickedIndex = $derived.by((): number | null => {
	sourceFiles;
	context;
	return null;
});
let selectedCount = $derived(selectedLineIndices.size);
// A comment's selection can hold context lines, which staging leaves alone.
const selectedChanges = $derived.by((): number[] => {
	const lines = selectedHunkLines();
	return Array.from(selectedLineIndices).filter(
		(i) => lines[i] !== undefined && isChange(lines[i]),
	);
});

// Drag-to-select state. A drag paints selection across contiguous lines within a
// single hunk: the start line's current state picks the mode (start unselected →
// the drag selects, start selected → it deselects), then each line the cursor
// enters fills the range [anchor..current] against the snapshot taken at drag start.
// The pointer is followed by a document listener that lives only as long as the
// drag, and its `e.buttons === 1` guard makes a drag that never saw its release inert.
let dragMode: "add" | "remove" = "add";
let dragAnchorIndex: number | null = null;
let dragBaseSet: Set<number> | null = null;
let dragHunkLines: DiffLine[] | null = null;
let dragHunkKey: string | null = null;
// In the split layout a drag stays on the side it started from, so a removed
// line's drag never paints the added lines beside it.
let dragSide: Side | null = null;
// Reactive, so the selection's actions let the pointer through to the
// lines under it while the press that is making the selection is held.
let pressHeld = $state(false);

let collapsedFiles = $derived.by(() => {
	sourceFiles;
	return new Set<string>();
});

// Commit-diff comment composer host state. `commitOid` and `isMerge`
// derive from the threaded commitDetail; the composer opens for a specific
// (file, hunk) when the user clicks the Comment affordance.
//
// Working-tree (unstaged) commenting: the anchor's commit_oid is the
// get-or-create snapshot OID returned by ensure_working_tree_snapshot, not a
// commitDetail oid (commitDetail is null for the working tree). Scope commitOid
// to the mode so a stale snapshot oid can never leak into staged/commit views.
let workingTreeSnapshotOid = $state<string | null>(null);
const commitOid = $derived(
	diffKind === "unstaged"
		? (workingTreeSnapshotOid ?? "")
		: (commitDetail?.oid ?? ""),
);
const isMerge = $derived((commitDetail?.parent_oids.length ?? 0) > 1);
// The toolbar names the selected file's status and, for a rename, where it came
// from. Both live on the diff itself, so the header reads them from the same
// list the viewer renders.
const selectedPath = $derived(
	selectedKey === null ? null : displayPath(selectedKey),
);
const selectedFile = $derived(
	selectedKey === null
		? undefined
		: sourceFiles.find((file) => fileKey(file) === selectedKey),
);
// Review anchors and auxiliary previews store paths as UTF-8 text.
const byteEscapedPath = $derived(
	Boolean(selectedFile?.path_bytes || selectedFile?.old_path_bytes),
);
const takesComments = $derived(reviewAllowsComments && !byteEscapedPath);
// Whether a selected line can take a new comment here, as the hunk's Comment
// action can.
const linesTakeComments = $derived(takesComments && !isMerge);
// A file opened whole shows its content rather than a change, so it names no
// status.
const selectedStatus = $derived(
	diffKind === "current_file" ? null : (selectedFile?.status ?? null),
);
const localComposerSession = createReviewComposerSession();
const activeComposerSession = $derived(composerSession ?? localComposerSession);
const defaultComposerTarget = $derived.by((): ReviewComposerTarget => {
	if (diffKind === "commit")
		return {
			context: "normal",
			kind: "commit",
			commitOid: commitDetail?.oid ?? null,
			compareBaseOid: compareBaseOid ?? null,
			filePath: selectedPath,
		};
	return {
		context: "normal",
		kind: diffKind,
		commitOid: null,
		compareBaseOid: null,
		filePath: selectedPath,
	};
});
const activeComposerTarget = $derived(composerTarget ?? defaultComposerTarget);
const composerTargetMatches = $derived(
	activeComposerSession.target === null ||
		reviewComposerTargetsEqual(
			activeComposerSession.target,
			activeComposerTarget,
		),
);
const composerOpen = $derived(
	activeComposerSession.mode === "diff" && composerTargetMatches,
);
const composerReviewId = $derived(activeComposerSession.originatingReviewId);
// The diff-path capture is built ONCE, synchronously, when the composer opens (range +
// excerpt from the hunk) and injected as a stable `captured` result — NOT derived
// reactively from selectedLineIndices. The commit_oid is left empty here and filled at
// submit by resolveCommentCommitOid. Capturing up-front keeps the range immune to a
// later selection clear (e.g. a repo-changed-driven diff refetch), which otherwise
// recomputed it over an emptied selection → Math.min(...[]) = Infinity.
const diffCaptured = $derived(
	composerOpen ? activeComposerSession.captured : null,
);
let composer = $state<CommentComposer | null>(null);

// Full-file capture host state. The selection lives in FullFileView;
// the host receives the chosen flat indices on the Comment affordance click and
// builds the captured FullFile anchor + plain excerpt via buildFullFileAnchor,
// then reuses CommentComposer with that injected result. Merge commits ARE valid
// here, so there is no isMerge guard, unlike the diff path.
let fullFileView = $state<FullFileView | null>(null);
// Navigation's handle, from whichever virtualized view is mounted.
const nav = $derived<DiffNav | null>(diffNav ?? fullFileView);
const sourceSubject = $derived(
	JSON.stringify([
		repoPath,
		diffKind,
		selectedKey,
		diffKind === "commit" ? commitDetail?.oid : null,
		{ compareBaseOid },
	]),
);

function diffSides(): DiffSides {
	const after = afterRev(diffKind, commitDetail?.oid ?? "");
	return {
		before: beforeRev(
			diffKind,
			commitDetail?.parent_oids[0] ?? null,
			compareBaseOid,
		),
		after,
		afterIsLocalWork: after.type === "commit" && localCommits().has(after.oid),
	};
}
// The credit and the column hold what the reader chose, so they are built anew
// only when the repository or the way to show a change comes or goes. A parent
// that hands its props through one object signals every prop when any moves,
// and a derived passes a change on only when its value changes.
const showsChanges = $derived(onopencredit !== undefined);
const authorsRepo = $derived(repoPath);
const blameOptions = $derived(diffPreferences.blameOptions(authorsRepo));
// A stash saves the working tree as its own commit and the index as its
// second parent, so a line either holds reads as stashed in that layer.
function localCommits(): LocalCommits {
	const commits = new Map<string, UncommittedChange>();
	for (const snapshot of reviewSnapshots)
		commits.set(snapshot, SNAPSHOT_CHANGE);
	if (!commitDetail?.is_stash) return commits;

	commits.set(commitDetail.oid, {
		commit: null,
		layer: "unstaged",
		stashed: true,
	});
	const savedIndex = commitDetail.parent_oids[1];
	if (savedIndex !== undefined)
		commits.set(savedIndex, { commit: null, layer: "staged", stashed: true });
	return commits;
}
function lineAuthors() {
	return new LocalLineAuthors(
		new GitLineAuthors(authorsRepo, () => blameOptions),
		localCommits,
	);
}
const credit = $derived(
	showsChanges
		? new LineCredit({
				authors: lineAuthors(),
				enabled: () => diffPreferences.lineCredit,
				sides: diffSides,
				layers: layersOf,
				capacity: 200,
				leaveListsOut,
			})
		: null,
);
const blame = $derived(
	showsChanges
		? new BlameColumn({
				authors: lineAuthors(),
				sides: diffSides,
				layers: layersOf,
			})
		: null,
);
const offersBlame = $derived(blame !== null && diffPreferences.lineCredit);
let blameHalf = $state<LineSide>("new");
const creditOutsideRow = $derived(
	credit !== null &&
		!credit.drawnInRow &&
		(credit.answer.status === "ready" || credit.answer.status === "failed"),
);

$effect(() => {
	void sourceSubject;
	untrack(() => {
		credit?.clear();
		blame?.close();
	});
});

// A reload can change what the index and the working tree hold under the same
// diff, so nothing read before it still holds.
$effect(() => {
	const files = sourceFiles;
	untrack(() => {
		credit?.forget();
		reopenBlame(files);
	});
});

// What the working tree changes in each file shown whole, so a line there is
// credited where the index holds it. A file not read yet credits no line. A
// refresh keeps the last read until a newer one differs, so a write elsewhere
// in the repository leaves the credit and the blame column as they are. The
// read follows deriveds of the props, so a parent that signals every prop at
// once asks git nothing.
let unstagedChanges = $state.raw<ReadonlyMap<string, FileDiff | null>>(
	new Map(),
);
const NO_FILES: readonly FileDiff[] = [];
const wholeFiles = $derived(
	diffKind === "current_file" ? sourceFiles : NO_FILES,
);
const writes = $derived(refreshToken);

$effect(() => {
	void writes;
	const files = wholeFiles;
	const repo = authorsRepo;
	let current = true;
	untrack(() => keepOnly(files));

	for (const { path } of files)
		unstagedChangeOf(repo, path).then(
			(change) => {
				if (!current || sameData(unstagedChanges.get(path), change)) return;
				unstagedChanges = new Map(unstagedChanges).set(path, change);
			},
			(error) => {
				if (current)
					reportErrorToast(error, "Could not read the unstaged change");
			},
		);

	return () => {
		current = false;
	};
});

/** Drops what was read of any file `files` no longer hold. */
function keepOnly(files: readonly FileDiff[]) {
	const paths = new Set(files.map(({ path }) => path));
	const kept = [...unstagedChanges].filter(([path]) => paths.has(path));
	if (kept.length < unstagedChanges.size) unstagedChanges = new Map(kept);
}

// The blame options change who git credits for every line, a commit moves what
// the index held into HEAD while the diff stays the same, and what the working
// tree changes places each line of a file shown whole in the index, so nothing
// read before any of them still holds. A commit's own diff reads no local
// version.
const localHead = $derived(diffKind === "commit" ? null : headCommit);
$effect(() => {
	void blameOptions;
	void localHead;
	void unstagedChanges;
	untrack(() => {
		credit?.reread();
		reopenBlame(sourceFiles);
	});
});

$effect(() => {
	if (!offersBlame) untrack(() => blame?.close());
});

/** Reads the column's file again as `files` hold it, or closes the column where
 *  they no longer hold that file. */
function reopenBlame(files: readonly FileDiff[]) {
	const shown = blame?.file;
	if (!blame || !shown) return;

	const fresh = files.find((file) => fileKey(file) === fileKey(shown));
	if (fresh) void blame.open(fresh);
	else blame.close();
}

function openCredit(author: LineAuthor) {
	onopencredit?.(author);
}

/** The line credit's press: it opens the blame column from the reader's line
 *  while the column is closed, and the change that last touched the line once
 *  it is open. */
function pressCredit(author: LineAuthor) {
	const line = credit?.chosenLine;
	if (offersBlame && blame && !blame.file && line) {
		blameHalf = line.side;
		void blame.open(line.file);
		return;
	}
	openCredit(author);
}

function changeBlame(open: boolean) {
	if (!blame) return;
	if (!open) {
		blame.close();
		return;
	}

	const line = credit?.chosenLine;
	const file = line?.file ?? selectedFile;
	if (!file) return;
	blameHalf = line?.side ?? (file.status === "Deleted" ? "old" : "new");
	void blame.open(file);
}

function retryBlame() {
	if (blame?.status.kind === "failed" && blame.status.listRefused)
		leaveListsOut();
	else if (blame?.file) void blame.open(blame.file);
}

/** Blames without the ignore lists in this repository, as the reader asks where
 *  git refused one. The blame options turn them back on. */
function leaveListsOut() {
	diffPreferences.changeBlameOptions(authorsRepo, {
		...blameOptions,
		ignoreLists: { configured: false, root: false },
	});
}

async function showBlameOptions(anchor: DOMRect) {
	try {
		const offered = await safeInvoke<IgnoreLists>("blame_ignore_lists", {
			path: authorsRepo,
		});
		await showBlameOptionsMenu({
			anchor,
			offered,
			options: blameOptions,
			onchange: (chosen) =>
				diffPreferences.changeBlameOptions(authorsRepo, chosen),
		});
	} catch (e) {
		reportErrorToast(e, "Could not show the blame options");
	}
}

let sourceJump = $derived.by(
	(): {
		pending: { startLine: number; side: Side; threadId?: string } | null;
	} | null => {
		void sourceSubject;
		return null;
	},
);
const renderMode = $derived(
	sourceJump || byteEscapedPath ? "source" : diffPreferences.renderMode,
);
const fullFileComposerOpen = $derived(
	activeComposerSession.mode === "full-file" && composerTargetMatches,
);
const fullFileComposerPath = $derived(
	fullFileComposerOpen ? activeComposerSession.filePath : null,
);
const fullFileCaptured = $derived(
	fullFileComposerOpen ? activeComposerSession.captured : null,
);

// The open composer's capture, whichever path opened it.
const openCaptured = $derived(
	composerOpen && diffCaptured
		? diffCaptured
		: fullFileComposerOpen && fullFileCaptured
			? fullFileCaptured
			: null,
);
const diffComposer = $derived<DiffComposer | null>(
	openCaptured
		? {
				place: {
					path: openCaptured.anchor.file_path,
					side: openCaptured.anchor.side,
					startLine: openCaptured.anchor.start_line,
					endLine: openCaptured.anchor.end_line,
					wholeFile: "wholeFile" in openCaptured && openCaptured.wholeFile,
				},
				card: composerCard,
			}
		: null,
);

// The selected file's threads, counted by state for the badge in its header.
const selectedFileTally = $derived(
	selectedPath === null
		? null
		: tallyBadgeThreads(
				viewComments.filter(
					(thread) =>
						thread.anchor?.file_path === selectedPath ||
						thread.content_pin?.file_path === selectedPath,
				),
				reviewFilter,
			),
);

// A current-file view is the whole file by definition: there is no diff to show
// hunks of, so the user's hunk/full preference has nothing to choose between and
// the selection gestures full-file mode carries are the only ones that apply.
// The stored preference is left alone, so leaving this view restores it.
const effectiveContentMode = $derived(
	diffKind === "current_file" ? "full" : contentMode,
);

// The current-file composer's target. The backend reads the block out of the
// file at submit, so all it needs is the path and the range the selection
// covers; the anchor above supplies the range and its empty commit oid is never
// sent anywhere.
const currentFileTarget = $derived(
	diffKind === "current_file" && fullFileComposerPath && fullFileCaptured
		? {
				filePath: fullFileComposerPath,
				startLine: fullFileCaptured.anchor.start_line,
				endLine: fullFileCaptured.anchor.end_line,
			}
		: undefined,
);

async function confirmComposerReplacement(): Promise<boolean> {
	const session = activeComposerSession;
	const target = activeComposerTarget;
	const reviewId = activeReviewId;
	if (session.submitting) return false;
	if (session.mode === null) return true;

	// The panel handles discard when the card's row is outside the viewport.
	if (!composer) {
		if (!session.draft.valid) {
			session.close();
			return true;
		}
		const revision = session.draft.revision;
		const path = repoPath;
		const stillCurrent = () =>
			session === activeComposerSession &&
			session.draft.revision === revision &&
			reviewComposerTargetsEqual(target, activeComposerTarget) &&
			reviewId === activeReviewId;
		if (!(await askToDiscardComment()) || !stillCurrent()) return false;
		await session.settleAutosave();
		if (!stillCurrent()) return false;
		await deleteDraft(path).catch((error) =>
			reportErrorToast(error, "Discard draft failed"),
		);
		if (!stillCurrent()) return false;
		session.close();
		return true;
	}

	const proceed = await composer.confirmDiscardIfDirty();
	if (!proceed) return false;

	if (
		session !== activeComposerSession ||
		!reviewComposerTargetsEqual(target, activeComposerTarget) ||
		reviewId !== activeReviewId
	)
		return false;
	session.close();
	return true;
}

let disposed = false;
onDestroy(() => {
	disposed = true;
});

function closeComposerFor(session: ReviewComposerSession) {
	session.close();
	if (disposed || session !== activeComposerSession) return;

	workingTreeSnapshotOid = null;
	clearSelection();
}

const composerOnClose = $derived.by(() => {
	const session = activeComposerSession;
	return () => closeComposerFor(session);
});

// Open the comment composer SYNCHRONOUSLY. The composer only needs the line range,
// which comes from the hunk. The EXPENSIVE working-tree snapshot is deferred to
// submit (resolveCommentCommitOid) — that's what removed the click-to-open lag and
// the .git write (+ its self-inflicted reload) during compose. Opening establishes
// NOTHING: the draft row has no review foreign key, so the composer's first-keystroke
// autosave always has a home, and the review is created at submit — which is what
// makes a cancelled composer strand nothing.
// Working-tree (unstaged) scope guard: New-side only this pass. It
// uses the SAME resolveSide buildDiffAnchor uses, so guard and anchor agree on
// the mixed Add+Delete → New edge case. Commit-mode + staged are NOT guarded
// (staged anchors to the index snapshot whose parent is HEAD, so Old resolves too).
function takesRangeComment(status: DiffStatus, lines: DiffLine[]): boolean {
	return diffKind !== "unstaged" || resolveSide(status, lines) !== "Old";
}

async function openDiffComposer(
	fd: FileDiff,
	hunkIndex: number,
	indices: Set<number>,
): Promise<boolean> {
	if (isMerge) return false;
	if (indices.size === 0) return false;

	const hunkLines = fd.hunks[hunkIndex]?.lines ?? [];
	if (
		!takesRangeComment(
			fd.status,
			Array.from(indices).map((i) => hunkLines[i]),
		)
	) {
		showToast("Commenting on removed lines isn't supported yet", "error");
		return false;
	}
	const session = activeComposerSession;
	const target = activeComposerTarget;
	const reviewId = activeReviewId;
	if (!(await confirmComposerReplacement())) return false;
	if (
		session !== activeComposerSession ||
		!reviewComposerTargetsEqual(target, activeComposerTarget) ||
		reviewId !== activeReviewId
	)
		return false;

	// commit_oid is filled at submit by resolveCommentCommitOid; the range + excerpt
	// (all the composer renders) come from the hunk and are stable from this instant.
	session.openDiff(
		buildDiffAnchor("", fd, hunkIndex, indices),
		reviewId,
		target,
	);
	return true;
}

// Deferred submit-time resolution, which fixed a lag: start the review session and,
// for the working tree, create/reuse the snapshot commit — returning the anchor's
// commit_oid. Runs ONLY when the user submits, so opening is instant and Cancel is
// free. Returns null on failure; the composer stays open so the draft isn't lost.
//
// Snapshot kind by diff (the staged/unstaged base differ — see ensure_review_snapshot):
// - unstaged → "workdir" (HEAD→working tree); the unstaged diff's New side is the workdir.
// - staged   → "index"   (HEAD→index); the staged diff's New side is the index, and its
//              Old side is HEAD = the index snapshot's parent, so both sides resolve.
// - commit   → the viewed commit's oid (no snapshot).
const resolveCommentCommitOid = $derived.by(() => {
	const session = activeComposerSession;
	const target = session.target ?? activeComposerTarget;
	const path = repoPath;
	return async (): Promise<string | null> => {
		if (target.kind === "commit") return target.commitOid ?? "";
		const kind = target.kind === "staged" ? "index" : "workdir";
		try {
			const oid = await safeInvoke<string>("ensure_review_snapshot", {
				path,
				kind,
			});
			if (target.kind === "unstaged" && session === activeComposerSession) {
				workingTreeSnapshotOid = oid;
			}
			return oid;
		} catch (error) {
			reportErrorToast(error, "Failed to snapshot changes");
			return null;
		}
	};
});

// Comment on the user's current line selection; says whether the composer opened.
async function handleCommentLines(
	filePath: string,
	hunkIndex: number,
): Promise<boolean> {
	const fd = fileDiffs.find((f) => f.path === filePath);
	if (!fd) return false;
	return openDiffComposer(fd, hunkIndex, new Set(selectedLineIndices));
}

function selectedHunk(): {
	file: FileDiff;
	path: string;
	status: DiffStatus;
	hunkIdx: number;
	lines: DiffLine[];
} | null {
	for (const fd of fileDiffs) {
		for (const [hunkIdx, hunk] of fd.hunks.entries()) {
			if (`${fd.path}-${hunkIdx}` === selectedHunkKey)
				return {
					file: fd,
					path: fd.path,
					status: fd.status,
					hunkIdx,
					lines: hunk.lines,
				};
		}
	}
	return null;
}

function selectedHunkLines(): DiffLine[] {
	return selectedHunk()?.lines ?? [];
}

// What the index changed in each file the unstaged diff or a file shown whole
// shows, so a line there that HEAD holds lists its history from HEAD's line. A
// file not read yet offers no history, since its lines' place in HEAD is
// unknown until then. The read follows deriveds of the props, so a parent that
// signals every prop at once asks git nothing.
let stagedChanges = $state.raw<ReadonlyMap<string, FileDiff | null>>(new Map());
const headBelowIndex = $derived(
	(diffKind === "unstaged" || diffKind === "current_file") && onlinehistory
		? headCommit
		: null,
);
const stagedFiles = $derived(headBelowIndex === null ? NO_FILES : sourceFiles);

$effect(() => {
	void headBelowIndex;
	const files = stagedFiles;
	const repo = authorsRepo;
	let current = true;
	stagedChanges = new Map();

	for (const { path } of files)
		stagedChangeOf(repo, path).then(
			(change) => {
				if (current) stagedChanges = new Map(stagedChanges).set(path, change);
			},
			(error) => {
				if (current)
					reportErrorToast(error, "Could not read the staged change");
			},
		);

	return () => {
		current = false;
	};
});

function layersOf(file: FileDiff): Layers {
	const head = headCommit ?? undefined;

	return {
		head,
		staged: stagedChanges.get(file.path),
		unstaged: unstagedChanges.get(file.path),
	};
}

// What lists the commits that changed these lines, from the revision their
// side of the diff shows, or null where no commit holds them yet.
function linesHistory(
	file: FileDiff,
	lines: readonly DiffLine[],
): (() => void) | null {
	const list = onlinehistory;
	if (list === undefined) return null;

	const scope = lineHistoryOf(diffSides(), file, lines, layersOf(file));
	return typeof scope === "string" ? null : () => list(scope);
}

// What follows the characters selected in a line's code, from the revision its
// side of the diff shows, or null where no commit holds them yet.
function charactersHistory(
	file: FileDiff,
	line: DiffLine,
	side: LineSide,
	range: TextRange,
): (() => void) | null {
	const list = onlinehistory;
	if (list === undefined) return null;

	const scope = charactersHistoryOf(
		diffSides(),
		file,
		line,
		side,
		range,
		layersOf(file),
	);
	return typeof scope === "string" ? null : () => list(scope);
}

// The actions on the source lines a block of a rendered document shows: their
// history, from the revision their side holds, and the lines in the source.
function showBlockMenu(event: MouseEvent, file: FileDiff, source: BlockSource) {
	const list = onlinehistory;
	if (list === undefined) return;

	event.preventDefault();
	const side = source.side === "old" ? "Old" : "New";
	const show = () => scrollToLine(shownLineOf(source, side), source.last, side);
	const scope = spanHistoryOf(
		diffSides(),
		file,
		source.side,
		source,
		layersOf(file),
	);

	showBlockSourceMenu({
		history:
			typeof scope === "string"
				? scope
				: () => {
						show();
						list(scope);
					},
		show,
		copies: !(window.getSelection()?.isCollapsed ?? true),
	}).catch((error) => reportErrorToast(error, "Could not show the menu"));
}

// The first line of `source` a hunk shows, since a block of a document shown in
// hunks can start above the context its change shows.
function shownLineOf(source: BlockSource, side: Side): number {
	for (let line = source.first; line <= source.last; line++)
		if (hunkContaining(line, side) !== null) return line;

	return source.first;
}

// Where the selection's actions sit: its last line, from the press that starts
// the range, while no composer is open. It offers a comment where the composer
// would take the selected lines, and their history where a commit holds them.
const selectionActions = $derived.by(() => {
	if (composerOpen) return null;

	const hunk = selectedHunk();
	if (!hunk) return null;
	const indices = [...selectedLineIndices];
	if (indices.length === 0) return null;

	const lines = indices.map((i) => hunk.lines[i]);
	const commentCount =
		linesTakeComments && takesRangeComment(hunk.status, lines)
			? spanOf(sourceLineRange(resolveSide(hunk.status, lines), lines))
			: null;
	const history = linesHistory(hunk.file, lines);
	if (commentCount === null && history === null) return null;

	return { ...hunk, lineIndex: Math.max(...indices), commentCount, history };
});

function spanOf(range: { start_line: number; end_line: number }): number {
	return range.end_line - range.start_line + 1;
}

const selectionTakesComment = $derived(
	selectionActions !== null && selectionActions.commentCount !== null,
);

function commentOnSelection() {
	if (selectionActions)
		void handleCommentLines(selectionActions.path, selectionActions.hunkIdx);
}

// Whole-hunk Comment affordance: comment a hunk without first
// selecting lines. Synthesize the hunk's selectable (non-context) indices and open
// the composer with that stable set. Does NOT mutate the visible selection.
async function handleCommentHunk(filePath: string, hunkIndex: number) {
	const fd = fileDiffs.find((f) => f.path === filePath);
	const hunk = fd?.hunks[hunkIndex];
	if (!fd || !hunk) return;
	await openDiffComposer(fd, hunkIndex, hunkSelectableIndices(hunk));
}

// Full-file analog. NO isMerge guard (merge commits are valid for full-file),
// NO Old-side guard (full-file is always New-side, buildFullFileAnchor). Establishes
// nothing on open (see openDiffComposer); the EXPENSIVE working-tree snapshot stays
// deferred to submit (resolveCommentCommitOid).
async function openFullFileComposer(
	fd: FileDiff,
	indices: Set<number>,
	wholeFile = false,
) {
	if (indices.size === 0) return;
	const session = activeComposerSession;
	const target = activeComposerTarget;
	const reviewId = activeReviewId;
	if (!(await confirmComposerReplacement())) return;
	if (
		session !== activeComposerSession ||
		!reviewComposerTargetsEqual(target, activeComposerTarget) ||
		reviewId !== activeReviewId
	)
		return;

	session.openFullFile(
		fd.path,
		{ ...buildFullFileAnchor(commitOid, fd, indices), wholeFile },
		reviewId,
		target,
	);
}

async function handleCommentFullFile(filePath: string, indices: Set<number>) {
	const fd = fileDiffs.find((file) => file.path === filePath);
	if (!fd) return;

	await openFullFileComposer(fd, indices);
}

// The full-file selection stretched while a comment on that file is open: the
// comment follows it and keeps its text.
function handleExtendFullFileComment(filePath: string, indices: Set<number>) {
	const fd = fileDiffs.find((file) => file.path === filePath);
	if (
		!fd ||
		!fullFileComposerOpen ||
		fullFileComposerPath !== filePath ||
		activeComposerSession.submitting
	)
		return;

	activeComposerSession.openFullFile(
		filePath,
		buildFullFileAnchor(commitOid, fd, indices),
		activeReviewId,
		activeComposerTarget,
	);
}

async function loadFullFileForComment(
	filePath: string,
): Promise<FileDiff | null> {
	if (contentMode === "full" && !loading && !payloadStale && !loadError) {
		return fileDiffs.find((file) => file.path === filePath) ?? null;
	}
	if (!onloadfullfile) return null;

	try {
		return await onloadfullfile(filePath);
	} catch (error) {
		reportErrorToast(error, "Failed to load full file");
		return null;
	}
}

// One-click whole-file Comment: comment every change in the file
// without first selecting lines or switching to full-file view — the file-level
// analog of "Comment Hunk". Synthesizes the file's new-side line set and reuses
// the full-file composer path (Source=FullFile, New-side, snapshot-resolved at
// submit). A pure-deletion file has no new side → deferred, same as the diff
// guard. Operates on the toolbar's current `selectedPath` (like Stage File).
async function handleCommentFile() {
	if (!takesComments || !selectedPath) return;
	const filePath = selectedPath;
	const session = activeComposerSession;
	const target = activeComposerTarget;
	const reviewId = activeReviewId;

	const fd = await loadFullFileForComment(filePath);
	if (
		!fd ||
		selectedPath !== filePath ||
		session !== activeComposerSession ||
		!reviewComposerTargetsEqual(target, activeComposerTarget) ||
		reviewId !== activeReviewId
	)
		return;

	const indices = fileSelectableIndices(fd);
	if (indices.size === 0) {
		showToast("Commenting on removed lines isn't supported yet", "error");
		return;
	}
	await openFullFileComposer(fd, indices, true);
}

function currentDiffOptions(): DiffRequestOptions {
	return diffPreferences.requestOptions(contentMode);
}

function handleContentModeChange(mode: ContentMode) {
	clearSelection();
	oncontentmodechange(mode);
}

function handleLayoutModeChange(mode: LayoutMode) {
	clearSelection();
	diffPreferences.changeLayoutMode(mode);
}

function handleRenderModeChange(mode: RenderMode) {
	sourceJump = null;
	if (mode !== diffPreferences.renderMode)
		diffPreferences.changeRenderMode(mode);
}

function clearSelection() {
	stopDrag();
	selectedHunkKey = null;
	selectedLineIndices = new Set();
	lastClickedIndex = null;
	// Reset the full-file view's own selection state so it never goes stale across
	// mode/layout toggles or Escape (null when not mounted in full-file mode).
	fullFileView?.clearSelection();
}

// The hunk whose old- or new-side span covers `startLine`, branching on `side`
// because an Old-side anchor's line number is a parent-tree coordinate and a
// New-side anchor's is a commit-tree coordinate.
function hunkContaining(
	startLine: number,
	side: Side,
): { path: string; hunkIdx: number; lines: DiffLine[] } | null {
	for (const fd of fileDiffs) {
		for (const [hunkIdx, hunk] of fd.hunks.entries()) {
			const start = side === "Old" ? hunk.old_start : hunk.new_start;
			const count = side === "Old" ? hunk.old_lines : hunk.new_lines;

			if (startLine >= start && startLine <= start + count - 1) {
				return { path: fd.path, hunkIdx, lines: hunk.lines };
			}
		}
	}

	return null;
}

// The review panel anchors a comment to a line NUMBER; the row model is keyed by
// the line's index inside its hunk, and nothing else in the codebase maps one to
// the other. A number the hunk does not carry on the requested side reports -1,
// which the view reads as "scroll to the hunk" — the element path's behavior.
function lineIndexIn(lines: DiffLine[], startLine: number, side: Side): number {
	return lines.findIndex(
		(line) =>
			(side === "Old" ? line.old_lineno : line.new_lineno) === startLine,
	);
}

// Jump-to-range: scroll to and transiently highlight a
// comment's anchored line. A line no hunk shows lands on the comment row drawn
// between the hunks for it, and a line drawn nowhere falls back to the first
// hunk, so the file is at least brought into view.
export function scrollToLine(
	startLine: number,
	_endLine: number,
	side: Side = "New",
	threadId?: string,
) {
	if (
		!nav?.isReady() ||
		(diffPreferences.renderMode === "rendered" &&
			selectedPath &&
			isMarkdownPath(selectedPath))
	) {
		sourceJump = { pending: { startLine, side, threadId } };
		return;
	}

	scrollInSource(nav, startLine, side, threadId);
}

$effect(() => {
	const request = sourceJump?.pending;
	const source = nav;
	if (!request || !source?.isReady()) return;

	sourceJump = { pending: null };
	untrack(() =>
		scrollInSource(source, request.startLine, request.side, request.threadId),
	);
});

function scrollInSource(
	source: DiffNav,
	startLine: number,
	side: Side,
	threadId?: string,
) {
	if (threadId && source.scrollToRangeThread(threadId)) return;

	const target = hunkContaining(startLine, side);
	const ordinal = target ? source.ordinalOf(target.path, target.hunkIdx) : -1;
	if (!target || ordinal < 0) {
		const drawn = fileDiffs.some((fd) =>
			source.scrollToThread(fd.path, side, startLine),
		);
		if (!drawn) source.scrollToHunk(0);
		return;
	}

	source.scrollToLine(
		target.path,
		target.hunkIdx,
		lineIndexIn(target.lines, startLine, side),
	);
}

// A jump lands on a thread the reader asked to read, so it opens the thread too.
export function jumpToThread(
	thread: Thread,
	startLine: number,
	endLine: number,
	side: Side,
) {
	flushSync(() => folds.open(thread));
	scrollToLine(startLine, endLine, side, thread.id);
}

function toggleFileCollapsed(path: string) {
	const next = new Set(collapsedFiles);
	if (next.has(path)) next.delete(path);
	else next.add(path);
	collapsedFiles = next;
}

$effect(() => {
	// Escape with lines selected clears them and leaves the diff open. Listening
	// on the document puts it after a menu that claims Escape on the window
	// first and before the view's own Escape on the window, which closes the
	// diff unless the event arrives already handled.
	function clearSelectionOnEscape(e: KeyboardEvent) {
		if (!keysActive || e.defaultPrevented) return;
		if (keyChord(e) !== "Escape") return;
		if (focusInEditable(document.activeElement)) return;

		if (selectedCount > 0 || fullFileView?.hasSelection()) {
			e.preventDefault();
			clearSelection();
		} else if (credit?.chosenLine) {
			e.preventDefault();
			credit.clear();
		} else if (blame?.file) {
			e.preventDefault();
			blame.close();
		}
	}

	function handleKeydown(e: KeyboardEvent) {
		if (!keysActive) return;
		if (focusInEditable(document.activeElement)) return;

		const chord = keyChord(e);
		// The range a held press is dragging is not final until the release.
		if (chord === "c" && selectionTakesComment && !pressHeld) {
			e.preventDefault();
			commentOnSelection();
			return;
		}

		if (chord === "]") {
			e.preventDefault();
			(nav ?? renderedView)?.step(1);
		} else if (chord === "[") {
			e.preventDefault();
			(nav ?? renderedView)?.step(-1);
		}
	}
	document.addEventListener("keydown", clearSelectionOnEscape);
	window.addEventListener("keydown", handleKeydown);
	window.addEventListener("mouseup", stopDrag);
	return () => {
		document.removeEventListener("keydown", clearSelectionOnEscape);
		window.removeEventListener("keydown", handleKeydown);
		window.removeEventListener("mouseup", stopDrag);
		stopDrag();
	};
});

$effect(() => {
	fileDiffs;
	fullFileView?.clearSelection();
});

type StagingTarget =
	| { unit: "file" }
	| { unit: "hunk" | "lines"; hunkIndex: number };

function confirmDiscard(
	filePath: string,
	unit: StagingTarget["unit"],
	lineCount: number,
) {
	if (unit === "file") {
		const isUntracked =
			fileDiffs.find((file) => file.path === filePath)?.status === "Untracked";
		return ask(
			isUntracked
				? `Delete ${filePath}? This file is untracked and will be permanently removed. This cannot be undone.`
				: `Discard changes to ${filePath}? This cannot be undone.`,
			{
				title: isUntracked ? "Delete File" : "Discard Changes",
				kind: "warning",
				okLabel: isUntracked ? "Delete" : "Discard",
			},
		);
	}

	if (unit === "hunk") {
		return ask("Discard this hunk? This cannot be undone.", {
			title: "Discard Hunk",
			kind: "warning",
			okLabel: "Discard Hunk",
		});
	}

	return ask(
		`Discard ${lineCount} selected ${lineCount === 1 ? "line" : "lines"}? This cannot be undone.`,
		{
			title: "Discard Lines",
			kind: "warning",
			okLabel: lineCount === 1 ? "Discard Line" : "Discard Lines",
		},
	);
}

function discardSuccess(
	filePath: string,
	unit: StagingTarget["unit"],
	lineCount: number,
) {
	if (unit === "file") return `Discarded ${filePath}`;
	if (unit === "hunk") return "Discarded hunk";

	return `Discarded ${lineCount} ${lineCount === 1 ? "line" : "lines"}`;
}

// What a hunk or line action names: the hunk as this render shows it, taken at the
// click, because the diff can reload before the action runs.
function shownHunk(filePath: string, hunkIndex: number): ShownHunk {
	const hunk = sourceFiles.find((fd) => fd.path === filePath)?.hunks[hunkIndex];
	if (!hunk?.fingerprint)
		throw new Error(`${filePath} shows no actionable hunk ${hunkIndex}`);

	return { old_start: hunk.old_start, fingerprint: hunk.fingerprint };
}

async function changeStaging(
	filePath: string,
	action: StagingAction,
	target: StagingTarget,
) {
	if (
		hunkOperationInFlight ||
		(diffKind !== "unstaged" && diffKind !== "staged")
	)
		return;

	const completion = onstagingaction?.(filePath, diffKind);
	const selectedLines = selectedLineIndices;
	const isCurrent = () => completion?.isCurrent() ?? true;
	const clearOriginalLines = () => {
		if (isCurrent() && selectedLineIndices === selectedLines) clearSelection();
	};
	const { unit } = target;
	const offset =
		target.unit === "lines" && context?.file.path === filePath
			? context.offset(target.hunkIndex)
			: 0;
	const lineIndices =
		unit === "lines" ? selectedChanges.map((i) => i - offset) : undefined;
	const lineCount = lineIndices?.length ?? 0;

	hunkOperationInFlight = true;
	try {
		const args = {
			path: repoPath,
			filePath,
			...(target.unit !== "file" && {
				hunk: shownHunk(filePath, target.hunkIndex),
				options: currentDiffOptions(),
			}),
			...(lineIndices && { lineIndices }),
		};

		if (
			action === "discard" &&
			!(await confirmDiscard(filePath, unit, lineCount))
		)
			return;

		const outcome = await safeInvoke<LineActionOutcome | undefined>(
			`${action}_${unit}`,
			args,
		);
		if (action === "discard")
			showToast(discardSuccess(filePath, unit, lineCount), "success");
		if (unit === "lines") clearOriginalLines();

		// A hunk can leave a whitespace or mode change that the diff hides.
		const emptied = unit === "file" || outcome?.file_still_changed === false;
		await completion?.complete(emptied ? action : undefined);
	} catch (error) {
		if (isTrunkError(error) && error.code === "stale_hunk") {
			const refreshed = isCurrent()
				? " The diff now shows the file as it is."
				: "";
			clearOriginalLines();
			showToast(
				`${filePath} changed since its diff was shown, so nothing was done.${refreshed}`,
				"error",
			);
			await completion?.complete();
		} else {
			const verb = action.charAt(0).toUpperCase() + action.slice(1);
			reportWriteFailure(
				connections,
				repoPath,
				WRITES[action],
				error,
				`${verb} ${unit} failed`,
			);
			if (isTrunkError(error) && error.code === "file_conflicted")
				await completion?.complete();
		}
	} finally {
		hunkOperationInFlight = false;
	}
}

function changeSelectedFile(action: StagingAction) {
	if (selectedPath)
		return changeStaging(selectedPath, action, { unit: "file" });
}

// Whether the open diff composer is on exactly the selected lines, as one opened
// from a selection is. Only then can a shift-press stretch it: a comment on a
// whole hunk, or on one hunk while the selection sits in another, has no
// selection of its own to grow.
const composerFollowsSelection = $derived.by(() => {
	const anchor = diffCaptured?.anchor;
	if (!anchor || lastClickedIndex === null || selectedLineIndices.size === 0)
		return false;

	const prefix = `${anchor.file_path}-`;
	if (!selectedHunkKey?.startsWith(prefix)) return false;

	const fd = fileDiffs.find((file) => file.path === anchor.file_path);
	const hunkIdx = Number(selectedHunkKey.slice(prefix.length));
	if (!fd || !Number.isInteger(hunkIdx)) return false;

	const selected = buildDiffAnchor("", fd, hunkIdx, selectedLineIndices).anchor;
	return (
		selected.side === anchor.side &&
		selected.start_line === anchor.start_line &&
		selected.end_line === anchor.end_line
	);
});

// The selection with the lines from the last clicked one to this one added.
function shiftExtended(
	from: number,
	to: number,
	hunkLines: DiffLine[],
): Set<number> {
	return new Set([
		...selectedLineIndices,
		...linesBetween(from, to, hunkLines, false),
	]);
}

function linesBetween(
	from: number,
	to: number,
	hunkLines: DiffLine[],
	forComment: boolean,
): Set<number> {
	const lines = new Set<number>();
	for (let i = Math.min(from, to); i <= Math.max(from, to); i++) {
		const line = hunkLines[i];
		if (!line) continue;
		if (forComment ? takesNewComment(diffKind, line) : selects(line)) {
			lines.add(i);
		}
	}
	return lines;
}

// A shift-press while composing on lines of this hunk sets the comment's range
// to run from the line it started on to the pressed one, so it grows or shrinks,
// and keeps what was written, as the composer's hint promises. Anything else is not an extension, and the caller goes on to treat
// the press as a new selection. Returns whether it extended.
function extendComposerTo(
	filePath: string,
	hunkIdx: number,
	lineIndex: number,
	hunkLines: DiffLine[],
): boolean {
	const fd = fileDiffs.find((file) => file.path === filePath);
	if (
		!composerFollowsSelection ||
		activeComposerSession.submitting ||
		!fd ||
		`${filePath}-${hunkIdx}` !== selectedHunkKey ||
		lastClickedIndex === null
	)
		return false;

	const range = linesBetween(lastClickedIndex, lineIndex, hunkLines, true);
	selectedLineIndices = range;
	activeComposerSession.openDiff(
		buildDiffAnchor("", fd, hunkIdx, range),
		activeReviewId,
		activeComposerTarget,
	);
	return true;
}

async function handleLineClick(
	filePath: string,
	hunkIdx: number,
	lineIndex: number,
	hunkLines: DiffLine[],
	e: MouseEvent,
) {
	if (!selects(hunkLines[lineIndex])) return;

	if (e.shiftKey && extendComposerTo(filePath, hunkIdx, lineIndex, hunkLines))
		return;

	// Switching to a new range while an open composer holds a dirty draft
	// prompts a discard confirmation. On cancel, keep the current selection and
	// composer; on confirm (or empty draft), close the composer and proceed.
	if (composerOpen && !(await confirmComposerReplacement())) return;

	const hunkKey = `${filePath}-${hunkIdx}`;

	if (hunkKey !== selectedHunkKey) {
		selectedHunkKey = hunkKey;
		selectedLineIndices = new Set([lineIndex]);
		lastClickedIndex = lineIndex;
		return;
	}

	if (e.shiftKey && lastClickedIndex !== null) {
		e.preventDefault();
		selectedLineIndices = shiftExtended(lastClickedIndex, lineIndex, hunkLines);
	} else {
		const newSet = new Set(selectedLineIndices);
		if (newSet.has(lineIndex)) {
			newSet.delete(lineIndex);
		} else {
			newSet.add(lineIndex);
		}
		selectedLineIndices = newSet;
		lastClickedIndex = lineIndex;
	}
}

// Paint selectedLineIndices for the active drag: range [anchor..current] over the
// snapshot taken at drag start, applying dragMode.
function applyDragRange(currentIndex: number) {
	if (
		dragAnchorIndex === null ||
		dragBaseSet === null ||
		dragHunkLines === null
	)
		return;
	const start = Math.min(dragAnchorIndex, currentIndex);
	const end = Math.max(dragAnchorIndex, currentIndex);
	const newSet = new Set(dragBaseSet);
	for (let i = start; i <= end; i++) {
		const line = dragHunkLines[i];
		if (!line || !paints(line)) continue;
		if (dragMode === "add") newSet.add(i);
		else newSet.delete(i);
	}
	selectedHunkKey = dragHunkKey;
	selectedLineIndices = newSet;
}

// An unchanged line draws on both sides of the split layout, so a drag from
// either side takes it.
function paints(line: DiffLine): boolean {
	if (!selects(line)) return false;
	return (
		line.origin === "Context" ||
		dragSide === null ||
		splitSide(line) === dragSide
	);
}

// A changed line selects for staging, and an unchanged one only where a
// comment can be left on it or its history listed, since staging has nothing
// to do with it.
function selects(line: DiffLine | undefined): boolean {
	if (!line) return false;

	return (
		isChange(line) ||
		(linesTakeComments && takesNewComment(diffKind, line)) ||
		(line.origin === "Context" && onlinehistory !== undefined)
	);
}

function beginDrag(
	hunkKey: string,
	lineIndex: number,
	hunkLines: DiffLine[],
	base: Set<number>,
	mode: "add" | "remove",
) {
	dragHunkKey = hunkKey;
	dragBaseSet = base;
	dragMode = mode;
	dragAnchorIndex = lineIndex;
	dragHunkLines = hunkLines;
	const line = hunkLines[lineIndex];
	dragSide =
		diffPreferences.layoutMode === "split" && line ? splitSide(line) : null;
	lastClickedIndex = lineIndex;
}

// Mouse press on a line: starts a drag-paint, or extends the range on Shift.
// Replaces the old click-to-toggle path (a plain click is a zero-length drag, so
// it still toggles); keyboard selection continues to flow through handleLineClick.
async function handleLineMouseDown(
	filePath: string,
	hunkIdx: number,
	lineIndex: number,
	hunkLines: DiffLine[],
	e: MouseEvent,
) {
	if (!selects(hunkLines[lineIndex])) return;
	// Suppress native text selection for the whole gesture — a drag crosses
	// Context lines and gutters that are otherwise user-selectable.
	e.preventDefault();
	document.getSelection()?.removeAllRanges();
	pressHeld = true;

	const hunkKey = `${filePath}-${hunkIdx}`;
	if (e.shiftKey && extendComposerTo(filePath, hunkIdx, lineIndex, hunkLines))
		return;

	// Switching to a new range while an open composer holds a dirty draft
	// prompts a discard confirmation. On cancel, keep selection and composer.
	if (composerOpen && !(await confirmComposerReplacement())) return;

	if (e.shiftKey && hunkKey === selectedHunkKey && lastClickedIndex !== null) {
		selectedLineIndices = shiftExtended(lastClickedIndex, lineIndex, hunkLines);
		lastClickedIndex = lineIndex;
		return;
	}

	if (hunkKey !== selectedHunkKey) {
		beginDrag(hunkKey, lineIndex, hunkLines, new Set(), "add");
	} else {
		const mode = selectedLineIndices.has(lineIndex) ? "remove" : "add";
		beginDrag(
			hunkKey,
			lineIndex,
			hunkLines,
			new Set(selectedLineIndices),
			mode,
		);
	}
	// The discard prompt above can outlast the press. A release it swallowed
	// leaves nothing to drag, and a listener added now would never come off.
	if (pressHeld) document.addEventListener("mouseover", extendDrag);
	applyDragRange(lineIndex);
}

// A drag's release leaves its first line as the anchor a shift-press measures
// from, as a click does.
function stopDrag() {
	pressHeld = false;
	document.removeEventListener("mouseover", extendDrag);

	if (dragAnchorIndex !== null) lastClickedIndex = dragAnchorIndex;
	dragAnchorIndex = null;
}

// The pointer moved onto another element during a drag: extend the painted range
// to the line under it. A move with no button held is ignored and must not end
// the drag: WebKit's scroll-synthesized hover events report no buttons mid-drag,
// and ending it there kills a live gutter drag.
function extendDrag(e: MouseEvent) {
	if (e.buttons !== 1) return;
	if (!(e.target instanceof Element)) return;

	const row = e.target.closest("[data-line-index]");
	if (!(row instanceof HTMLElement)) return;

	const { linePath, hunkIndex } = row.dataset;
	const lineIndex = Number(row.dataset.lineIndex);
	if (`${linePath}-${hunkIndex}` !== dragHunkKey) return;
	if (lineIndex === lastClickedIndex) return;

	applyDragRange(lineIndex);
	lastClickedIndex = lineIndex;
}
</script>

{#snippet toolbarCredit()}
	{#if credit?.chosenLine}
		<span class="text-text-subtle"
			>{credit.chosenLine.side === "old" ? "Before" : "After"} · line
			{credit.chosenLine.number}</span
		>
		<CreditLink
			answer={credit.answer}
			onopen={pressCredit}
			onbefore={onopenbefore}
			onretry={() => credit?.retry()}
		/>
	{/if}
{/snippet}

{#snippet composerCard(placement: ComposerPlacement)}
	{#if composerOpen && diffCaptured}
		<CommentComposer
			bind:this={composer}
			captured={diffCaptured}
			{placement}
			composerSession={activeComposerSession}
			extendable={composerFollowsSelection}
			{commitOid}
			resolveCommitOid={resolveCommentCommitOid}
			{repoPath}
			{activeReviewId}
			{activeReview}
			originatingReviewId={composerReviewId}
			canSubmit={takesComments}
			onclose={composerOnClose}
		/>
	{:else if fullFileComposerOpen && fullFileCaptured}
		<CommentComposer
			bind:this={composer}
			captured={fullFileCaptured}
			{placement}
			composerSession={activeComposerSession}
			extendable={!fullFileCaptured.wholeFile}
			currentFile={currentFileTarget}
			{commitOid}
			resolveCommitOid={currentFileTarget ? undefined : resolveCommentCommitOid}
			{repoPath}
			{activeReviewId}
			{activeReview}
			originatingReviewId={composerReviewId}
			canSubmit={takesComments}
			onclose={composerOnClose}
		/>
	{/if}
{/snippet}

<div
	bind:this={panel}
	{@attach findScope(openFind, () => find?.closeFind() ?? false)}
	class="h-full flex flex-col overflow-hidden bg-surface"
>
	<DiffToolbar
		navigation={diffKind === "current_file" ? null : nav}
		{contentMode}
		layoutMode={diffPreferences.layoutMode}
		{renderMode}
		oncontentmodechange={handleContentModeChange}
		onlayoutmodechange={handleLayoutModeChange}
		onrendermodechange={handleRenderModeChange}
		{selectedPath}
		{selectedStatus}
		selectedOldPath={selectedFile?.old_path ?? null}
		{diffKind}
		{hunkOperationInFlight}
		ignoreWhitespace={diffPreferences.ignoreWhitespace}
		showInvisibles={diffPreferences.showInvisibles}
		wordWrap={diffPreferences.wordWrap}
		takesComments={reviewAllowsComments}
		{byteEscapedPath}
		commentTally={selectedFileTally}
		onignorewhitespacechange={(ignore) =>
			diffPreferences.changeIgnoreWhitespace(ignore)}
		onshowinvisibleschange={(show) =>
			diffPreferences.changeShowInvisibles(show)}
		onwordwrapchange={(wrap) => diffPreferences.changeWordWrap(wrap)}
		onstagefile={() => changeSelectedFile("stage")}
		onunstagefile={() => changeSelectedFile("unstage")}
		ondiscardfile={() => changeSelectedFile("discard")}
		oncommentfile={handleCommentFile}
		{onclose}
		{onfilehistory}
		{fileHistoryOpen}
		{followFile}
		{backLabel}
		showsLines={!selectedFile?.is_binary}
		lineCredit={diffPreferences.lineCredit}
		offersLineCredit={credit !== null}
		onlinecreditchange={(shown) => diffPreferences.changeLineCredit(shown)}
		{offersBlame}
		blameOpen={blame?.file != null}
		blameBusy={blame?.status.kind === "loading"}
		blameFailure={blame?.status.kind === "failed" ? blame.status : null}
		onblamechange={changeBlame}
		onblameretry={retryBlame}
		onblameoptions={(anchor) => void showBlameOptions(anchor)}
		{blameHalf}
		onblamehalfchange={(half) => {
			blameHalf = half;
		}}
		credit={creditOutsideRow ? toolbarCredit : null}
	/>
	{#if credit}
		<span class="sr-only" aria-live="polite">{credit.news}</span>
	{/if}
	{@render lead?.()}
	<DiffViewer
		activeMatch={find?.currentMatch()}
		{folds}
		{keysActive}
		contentMode={effectiveContentMode}
		contextLines={diffPreferences.contextLines}
		layoutMode={diffPreferences.layoutMode}
		{renderMode}
		{fileDiffs}
		{context}
		{commitDetail}
		{compareBaseOid}
		{selectedPath}
		{openAtLine}
		{diffKind}
		{emptyCommit}
		{loading}
		{payloadStale}
		{superseded}
		{loadError}
		{onretry}
		{hunkOperationInFlight}
		ignoreWhitespace={diffPreferences.ignoreWhitespace}
		onignorewhitespacechange={(ignore) =>
			diffPreferences.changeIgnoreWhitespace(ignore)}
		showInvisibles={diffPreferences.showInvisibles}
		wordWrap={diffPreferences.wordWrap}
		{selectedHunkKey}
		{selectedLineIndices}
		{selectedCount}
		selectedChangeCount={selectedChanges.length}
		{isMerge}
		{collapsedFiles}
		bind:diffNav
		bind:renderedView
		onfilecollapsetoggle={toggleFileCollapsed}
		onlineclick={handleLineClick}
		onlinemousedown={handleLineMouseDown}
		onstagehunk={(filePath, hunkIndex) =>
			changeStaging(filePath, "stage", { unit: "hunk", hunkIndex })}
		onunstagehunk={(filePath, hunkIndex) =>
			changeStaging(filePath, "unstage", { unit: "hunk", hunkIndex })}
		ondiscardhunk={(filePath, hunkIndex) =>
			changeStaging(filePath, "discard", { unit: "hunk", hunkIndex })}
		onstagelines={(filePath, hunkIndex) =>
			changeStaging(filePath, "stage", { unit: "lines", hunkIndex })}
		onunstagelines={(filePath, hunkIndex) =>
			changeStaging(filePath, "unstage", { unit: "lines", hunkIndex })}
		ondiscardlines={(filePath, hunkIndex) =>
			changeStaging(filePath, "discard", { unit: "lines", hunkIndex })}
		oncommentlines={handleCommentLines}
		oncommenthunk={handleCommentHunk}
		selectionActions={selectionActions && {
			hunkKey: `${selectionActions.path}-${selectionActions.hunkIdx}`,
			lineIndex: selectionActions.lineIndex,
			commentCount: selectionActions.commentCount,
			history: selectionActions.history !== null,
			held: pressHeld,
		}}
		oncommentselection={commentOnSelection}
		onhistoryselection={() => selectionActions?.history?.()}
		{linesHistory}
		{charactersHistory}
		onblockcontextmenu={showBlockMenu}
		{credit}
		onopencredit={pressCredit}
		{blame}
		{blameHalf}
		onopenchange={openCredit}
		{onopenbefore}
		{commitOid}
		{repoPath}
		{takesComments}
		selectsLine={selects}
		{reviewFilter}
		{viewComments}
		{editorSessionForThread}
		{refreshToken}
		oncommentfullfile={handleCommentFullFile}
		onextendcomment={handleExtendFullFileComment}
		composer={diffComposer}
		bind:fullFileView
	>
		<DiffFind
			bind:this={find}
			{focusDiff}
			source={nav}
			subject={sourceSubject}
			enabled={keysActive &&
				!renderedView &&
				!emptyCommit &&
				!loadError &&
				(loading ||
					fileDiffs.some((file) => !file.is_binary && file.hunks.length > 0))}
		/>
	</DiffViewer>
</div>
