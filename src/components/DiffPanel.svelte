<script lang="ts">
import { flushSync, type Snippet } from "svelte";
import { showBlockSourceMenu } from "../lib/block-source-menu.js";
import type {
	CommitDetail,
	DiffLine,
	FileDiff,
	Review,
	Side,
	Thread,
} from "../lib/command-replies.js";
import type { PanelDiffKind } from "../lib/comment-matching.js";
import { resolveSide, sourceLineRange } from "../lib/diff-anchor.js";
import { DiffAuthors } from "../lib/diff-authors.svelte.js";
import { DiffCommenting } from "../lib/diff-commenting.svelte.js";
import { onDiffKeys } from "../lib/diff-keys.js";
import type { DiffNav } from "../lib/diff-nav.js";
import type { DiffPreferences } from "../lib/diff-preferences.svelte.js";
import type {
	ComposerPlacement,
	DiffComposer,
	ReadingLine,
} from "../lib/diff-rows.js";
import { DiffStaging } from "../lib/diff-staging.svelte.js";
import { isChange, takesNewComment } from "../lib/diff-utils.js";
import { showDiffViewMenu, type ViewToggle } from "../lib/diff-view-menu.js";
import { reportErrorToast } from "../lib/error-report.js";
import type { PressTarget } from "../lib/file-history-visit.svelte.js";
import { displayPath, fileKey } from "../lib/file-status.js";
import { findScope } from "../lib/find-scope.js";
import { HunkContext } from "../lib/hunk-context.svelte.js";
import type { LineAuthor } from "../lib/line-author.js";
import { hunkKey, LineSelection } from "../lib/line-selection.svelte.js";
import { machineConnections } from "../lib/machine-connections.svelte.js";
import { type BlockSource, isMarkdownPath } from "../lib/markdown.js";
import { afterRev, beforeRev } from "../lib/rev-spec.js";
import type {
	ReviewComposerSession,
	ReviewComposerTarget,
	ThreadEditorSession,
} from "../lib/review-editors.svelte.js";
import { tallyBadgeThreads } from "../lib/review-filter.js";
import {
	type DiffSides,
	type ShownFile,
	selectedLines,
	shownFileOf,
} from "../lib/shown-file.js";
import { SourceJump } from "../lib/source-jump.svelte.js";
import { ThreadFolds } from "../lib/thread-folds.svelte.js";
import type {
	ContentMode,
	LayoutMode,
	RenderMode,
	ReviewFilter,
} from "../lib/types.js";
import type {
	StagingAction,
	StagingActionCompletion,
	StagingSide,
} from "../lib/working-tree-file.js";
import CommentComposer from "./diff/CommentComposer.svelte";
import DiffFind from "./diff/DiffFind.svelte";
import DiffToolbar from "./diff/DiffToolbar.svelte";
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
	/** The line another file or commit opens at, in place of its top. */
	openAt?: ReadingLine | null;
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
	/** The review a new comment lands in; null when submitting starts one. */
	activeReviewId?: string | null;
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
	/** Shows the change that last touched a credited line, at that line, in the
	 *  history of `shown`, the file the diff shows. Without it the diff credits
	 *  no line. */
	onopencredit?: (author: LineAuthor, shown: ShownFile) => void;
	/** Shows the file as it stood just before the change that last touched a
	 *  credited line. Without it the credit offers no way there. */
	onopenbefore?: (author: LineAuthor, shown: ShownFile) => void;
	/** Presses for the history of the file a side of the diff shows, or closes
	 *  it while it is open. Without it the toolbar offers no history. */
	onfilehistory?: (shown: ShownFile) => void;
	/** Whether the history open is the one `shown` was pressed for. */
	fileHistoryOpen?: (shown: ShownFile) => boolean;
	/** Presses for the history of lines a side of the diff shows. Without it
	 *  the selection offers no history. */
	onlinehistory?: (target: PressTarget) => void;
	/** The commit HEAD names. A commit moves what the index held into HEAD
	 *  while the diff stays the same, so the credit reads again when it moves. */
	headCommit?: string | null;
}

let {
	fileDiffs: sourceFiles,
	commitDetail,
	compareBaseOid,
	selectedPath: selectedKey = null,
	openAt = null,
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
	fileHistoryOpen = () => false,
	onlinehistory,
	headCommit = null,
}: Props = $props();
let panel: HTMLDivElement;
let find = $state<DiffFind | null>(null);
let composer = $state<CommentComposer | null>(null);
let diffNav = $state<DiffNav | null>(null);
let renderedView = $state<RenderedDiff | null>(null);
let fullFileView = $state<FullFileView | null>(null);
// Navigation's handle, from whichever virtualized view is mounted.
const nav = $derived<DiffNav | null>(diffNav ?? fullFileView);

// One fold state for as long as the diff stays open, so a thread the reader
// folded, or a jump opened, stays that way across layouts, content modes and
// files, and under the no-changes note, which has no view of its own.
const folds = new ThreadFolds();
let collapsedFiles = $derived.by(() => {
	void sourceFiles;
	return new Set<string>();
});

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
// A file opened whole shows its content rather than a change, so it names no
// status.
const selectedStatus = $derived(
	diffKind === "current_file" ? null : (selectedFile?.status ?? null),
);
// Review anchors and auxiliary previews store paths as UTF-8 text.
const byteEscapedPath = $derived(
	Boolean(selectedFile?.path_bytes || selectedFile?.old_path_bytes),
);
const shownFile = $derived(
	selectedFile
		? shownFileOf(diffSides(), selectedFile, {
				ofCommit: diffKind === "commit" && compareBaseOid == null,
			})
		: null,
);
const sourceSubject = $derived(
	JSON.stringify([
		repoPath,
		diffKind,
		selectedKey,
		diffKind === "commit" ? commitDetail?.oid : null,
		{ compareBaseOid },
	]),
);

// A current-file view is the whole file by definition: there is no diff to show
// hunks of, so the user's hunk/full preference has nothing to choose between and
// the selection gestures full-file mode carries are the only ones that apply.
// The stored preference is left alone, so leaving this view restores it.
const effectiveContentMode = $derived(
	diffKind === "current_file" ? "full" : contentMode,
);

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

	const owner = new HunkContext(file, read, (hunkIndex, by) => {
		if (context === owner) selection.shift({ path: file.path, hunkIndex }, by);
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

const takesComments = $derived(reviewAllowsComments && !byteEscapedPath);
const isMerge = $derived((commitDetail?.parent_oids.length ?? 0) > 1);
// Whether a selected line can take a new comment here, as the hunk's Comment
// action can.
const linesTakeComments = $derived(takesComments && !isMerge);

const selection: LineSelection = new LineSelection({
	readLoaded: () => void [sourceFiles, context],
	files: () => fileDiffs,
	selects: selectsLine,
	split: () => diffPreferences.layoutMode === "split",
	stretchComment: (place) => comments.stretchTo(place),
	commenting: () => comments.mode === "diff",
	leaveComment: () => comments.leave(),
});
const comments: DiffCommenting = new DiffCommenting({
	selection,
	repoPath: () => repoPath,
	kind: () => diffKind,
	commit: () => commitDetail,
	compareBaseOid: () => compareBaseOid ?? null,
	filePath: () => selectedPath,
	files: () => fileDiffs,
	session: () => composerSession,
	target: () => composerTarget,
	reviewId: () => activeReviewId,
	composer: () => composer,
	readWhole,
	onclosed: clearSelection,
});
const staging = new DiffStaging({
	connections: machineConnections(),
	selection,
	repoPath: () => repoPath,
	kind: () => diffKind,
	files: () => sourceFiles,
	context: () => context,
	options: () => diffPreferences.requestOptions(contentMode),
	onaction: (filePath, side) => onstagingaction?.(filePath, side),
});
// A stash shown on its own is saved work the diff already names, so it leads to
// no change.
const authors = new DiffAuthors({
	preferences: () => diffPreferences,
	repoPath: () => repoPath,
	kind: () => diffKind,
	subject: () => sourceSubject,
	files: () => sourceFiles,
	selected: () => selectedFile,
	sides: diffSides,
	showsChanges: () =>
		onopencredit !== undefined &&
		!(commitDetail?.is_stash === true && compareBaseOid == null),
	headCommit: () => headCommit,
	refreshToken: () => refreshToken,
});
const jump = new SourceJump({
	subject: () => sourceSubject,
	files: () => fileDiffs,
	nav: () => nav,
	rendered: () =>
		diffPreferences.renderMode === "rendered" &&
		selectedPath !== null &&
		isMarkdownPath(selectedPath),
});
const renderMode = $derived(
	jump.showsSource || byteEscapedPath ? "source" : diffPreferences.renderMode,
);

const diffComposer = $derived<DiffComposer | null>(
	comments.place && { place: comments.place, card: composerCard },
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
// Where the selection's actions sit: its last line, from the press that starts
// the range, while no comment on lines is open. It offers a comment where one
// would take the selected lines, and their history where a commit holds them.
const selectionActions = $derived.by(() => {
	const { shown } = selection;
	if (comments.mode === "diff" || !shown || selection.lines.size === 0)
		return null;

	const { file } = shown;
	const places = [...selection.lines];
	const lines = places.map((i) => shown.lines[i]);
	const commentCount =
		linesTakeComments && comments.takesLines(file, lines)
			? spanOf(sourceLineRange(resolveSide(file.status, lines), lines))
			: null;
	const history = linesHistory(file, lines);
	if (commentCount === null && history === null) return null;

	return {
		hunkKey: hunkKey(shown),
		lineIndex: Math.max(...places),
		commentCount,
		history,
		held: selection.held,
	};
});

onDiffKeys({
	active: () => keysActive,
	letGo,
	comment: () => {
		// The range a held press is dragging is not final until the release.
		if (selectionActions?.commentCount == null || selection.held) return false;

		commentOnSelection();
		return true;
	},
	step: (direction) => (nav ?? renderedView)?.step(direction),
});

$effect(() => {
	void fileDiffs;
	fullFileView?.clearSelection();
});

export function openFind() {
	find?.openFind();
}

/** The line at the top of the source view, where a panel that shows the same
 *  diff again opens. */
export function readingLine(): ReadingLine | null {
	return nav?.readingLine() ?? null;
}

/** Scrolls to a thread and opens it, since the reader asked to read it. */
export function jumpToThread(thread: Thread, line: number, side: Side) {
	flushSync(() => folds.open(thread));
	jump.to({ line, side, threadId: thread.id });
}

function diffSides(): DiffSides {
	return {
		before: beforeRev(
			diffKind,
			commitDetail?.parent_oids[0] ?? null,
			compareBaseOid,
		),
		after:
			diffKind === "commit" && commitDetail === null
				? { type: "empty" }
				: afterRev(diffKind, commitDetail?.oid ?? ""),
	};
}

function focusDiff() {
	panel
		.querySelector<HTMLElement>(".exact-virtual-viewport")
		?.focus({ preventScroll: true });
}

function openCredit(author: LineAuthor) {
	if (shownFile !== null) onopencredit?.(author, shownFile);
}

function openBefore(author: LineAuthor) {
	if (shownFile !== null) onopenbefore?.(author, shownFile);
}

function pressFileHistory() {
	if (shownFile !== null) onfilehistory?.(shownFile);
}

/** Shows the More menu: the view's `toggles`, and the blame options where the
 *  diff can blame. */
async function showMore(anchor: DOMRect, toggles: ViewToggle[]) {
	const { blame, detection } = authors;
	try {
		await showDiffViewMenu({
			anchor,
			toggles,
			blame: blame && {
				detection,
				onchange: (chosen) => authors.changeDetection(chosen),
			},
		});
	} catch (e) {
		reportErrorToast(e, "Could not show the view options");
	}
}

/** What presses for the history of these lines, on the side of the diff they
 *  are shown on, or null where they are no lines of a file. */
function linesHistory(
	file: FileDiff,
	lines: readonly DiffLine[],
): (() => void) | null {
	const list = onlinehistory;
	if (list === undefined) return null;

	const ignoreWhitespace = diffPreferences.ignoreWhitespace;
	const shown = selectedLines(diffSides(), file, lines, ignoreWhitespace);
	return shown === null ? null : () => list({ kind: "lines", shown });
}

/** Shows the actions on the source lines a block of a rendered document
 *  shows. */
function showBlockMenu(event: MouseEvent, source: BlockSource) {
	event.preventDefault();

	showBlockSourceMenu({
		show: () => jump.toBlock(source),
		copies: !(window.getSelection()?.isCollapsed ?? true),
	}).catch((error) => reportErrorToast(error, "Could not show the menu"));
}

function spanOf(range: { start_line: number; end_line: number }): number {
	return range.end_line - range.start_line + 1;
}

/** A changed line selects for staging, and an unchanged one only where a
 *  comment can be left on it or its history listed, since staging has nothing
 *  to do with it. */
function selectsLine(line: DiffLine): boolean {
	return (
		isChange(line) ||
		(linesTakeComments && takesNewComment(diffKind, line)) ||
		(line.origin === "Context" && onlinehistory !== undefined)
	);
}

function commentOnSelection() {
	if (selection.hunk)
		void comments.openOnLines(selection.hunk, selection.lines);
}

function commentOnFile() {
	if (takesComments) void comments.openOnFile();
}

async function readWhole(filePath: string): Promise<FileDiff | null> {
	if (contentMode === "full" && !loading && !payloadStale && !loadError)
		return fileDiffs.find((file) => file.path === filePath) ?? null;
	if (!onloadfullfile) return null;

	try {
		return await onloadfullfile(filePath);
	} catch (error) {
		reportErrorToast(error, "Failed to load full file");
		return null;
	}
}

function changeContentMode(mode: ContentMode) {
	clearSelection();
	oncontentmodechange(mode);
}

function changeLayoutMode(mode: LayoutMode) {
	clearSelection();
	diffPreferences.changeLayoutMode(mode);
}

function changeRenderMode(mode: RenderMode) {
	jump.end();
	if (mode !== diffPreferences.renderMode)
		diffPreferences.changeRenderMode(mode);
}

function clearSelection() {
	selection.clear();
	fullFileView?.clearSelection();
}

/** Lets go of the selected lines, or of the credited line, or of the blame
 *  column, whichever the reader has first. */
function letGo(): boolean {
	const { credit, blame } = authors;
	if (selection.lines.size > 0 || fullFileView?.hasSelection())
		clearSelection();
	else if (credit?.chosenLine) credit.clear();
	else if (blame?.file) diffPreferences.changeBlameColumn(false);
	else return false;

	return true;
}

function toggleFileCollapsed(path: string) {
	const next = new Set(collapsedFiles);
	if (!next.delete(path)) next.add(path);
	collapsedFiles = next;
}

function changeFile(action: StagingAction) {
	if (selectedPath)
		void staging.apply(action, { unit: "file", path: selectedPath });
}

function changeHunk(action: StagingAction, path: string, hunkIndex: number) {
	void staging.apply(action, { unit: "hunk", path, hunkIndex });
}

function changeLines(action: StagingAction, path: string, hunkIndex: number) {
	void staging.apply(action, { unit: "lines", path, hunkIndex });
}
</script>

{#snippet composerCard(placement: ComposerPlacement)}
	{#if comments.captured}
		{@const currentFile = comments.currentFileLines}
		{#key comments.mode}
			<CommentComposer
				bind:this={composer}
				captured={comments.captured}
				{placement}
				composerSession={comments.session}
				extendable={comments.stretches}
				{currentFile}
				commitOid={comments.commitOid}
				resolveCommitOid={currentFile ? undefined : comments.resolveCommit}
				{repoPath}
				{activeReviewId}
				{activeReview}
				originatingReviewId={comments.session.originatingReviewId}
				canSubmit={takesComments}
				onclose={comments.close}
			/>
		{/key}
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
		oncontentmodechange={changeContentMode}
		onlayoutmodechange={changeLayoutMode}
		onrendermodechange={changeRenderMode}
		{selectedPath}
		{selectedStatus}
		selectedOldPath={selectedFile?.old_path ?? null}
		{diffKind}
		hunkOperationInFlight={staging.busy}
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
		onstagefile={() => changeFile("stage")}
		onunstagefile={() => changeFile("unstage")}
		ondiscardfile={() => changeFile("discard")}
		oncommentfile={commentOnFile}
		{onclose}
		onfilehistory={onfilehistory && pressFileHistory}
		fileHistoryPending={shownFile === null}
		fileHistoryOpen={shownFile !== null && fileHistoryOpen(shownFile)}
		{backLabel}
		showsLines={!selectedFile?.is_binary}
		offersBlame={authors.blame !== null}
		blameOpen={authors.blame?.file != null}
		blameBusy={authors.blame?.status.kind === "loading"}
		blameFailure={authors.blame?.status.kind === "failed"
			? authors.blame.status
			: null}
		onblamechange={(open) => diffPreferences.changeBlameColumn(open)}
		onblameretry={() => authors.retryBlame()}
		onmore={(anchor, toggles) => void showMore(anchor, toggles)}
	/>
	{#if authors.credit}
		<span class="sr-only" aria-live="polite">{authors.credit.news}</span>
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
		{openAt}
		{diffKind}
		{emptyCommit}
		{loading}
		{payloadStale}
		{superseded}
		{loadError}
		{onretry}
		hunkOperationInFlight={staging.busy}
		ignoreWhitespace={diffPreferences.ignoreWhitespace}
		onignorewhitespacechange={(ignore) =>
			diffPreferences.changeIgnoreWhitespace(ignore)}
		showInvisibles={diffPreferences.showInvisibles}
		wordWrap={diffPreferences.wordWrap}
		selectedHunkKey={selection.hunk && hunkKey(selection.hunk)}
		selectedLineIndices={selection.lines}
		selectedCount={selection.lines.size}
		selectedChangeCount={selection.changes.length}
		{isMerge}
		{collapsedFiles}
		bind:diffNav
		bind:renderedView
		onfilecollapsetoggle={toggleFileCollapsed}
		onlineclick={(path, hunkIndex, lineIndex, lines, e) =>
			selection.toggle({ path, hunkIndex, lineIndex, lines }, e)}
		onlinemousedown={(path, hunkIndex, lineIndex, lines, e) =>
			selection.press({ path, hunkIndex, lineIndex, lines }, e)}
		onstagehunk={(path, hunk) => changeHunk("stage", path, hunk)}
		onunstagehunk={(path, hunk) => changeHunk("unstage", path, hunk)}
		ondiscardhunk={(path, hunk) => changeHunk("discard", path, hunk)}
		onstagelines={(path, hunk) => changeLines("stage", path, hunk)}
		onunstagelines={(path, hunk) => changeLines("unstage", path, hunk)}
		ondiscardlines={(path, hunk) => changeLines("discard", path, hunk)}
		oncommentlines={commentOnSelection}
		oncommenthunk={(path, hunkIndex) =>
			comments.openOnHunk({ path, hunkIndex })}
		{selectionActions}
		oncommentselection={commentOnSelection}
		{linesHistory}
		onblockcontextmenu={showBlockMenu}
		credit={authors.credit}
		onopencredit={openCredit}
		blame={authors.blame}
		onopenchange={openCredit}
		onopenbefore={onopenbefore && openBefore}
		commitOid={comments.commitOid}
		{repoPath}
		{takesComments}
		{selectsLine}
		{reviewFilter}
		{viewComments}
		{editorSessionForThread}
		{refreshToken}
		oncommentfullfile={(path, lines) => comments.openInWholeFile(path, lines)}
		onextendcomment={(path, lines) => comments.stretchInWholeFile(path, lines)}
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
