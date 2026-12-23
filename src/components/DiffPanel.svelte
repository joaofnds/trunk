<script lang="ts">
import { flushSync, type Snippet } from "svelte";
import { showBlockSourceMenu } from "../lib/block-source-menu.js";
import type {
	CommitDetail,
	FileDiff,
	Review,
	Side,
	Thread,
} from "../lib/command-replies.js";
import type { PanelDiffKind } from "../lib/comment-matching.js";
import type { ComposerPlacement, DiffComposer } from "../lib/composer-place.js";
import { DiffAuthors } from "../lib/diff-authors.svelte.js";
import { DiffCommenting } from "../lib/diff-commenting.svelte.js";
import { onDiffKeys } from "../lib/diff-keys.js";
import type { DiffNav } from "../lib/diff-nav.js";
import type { DiffPreferences } from "../lib/diff-preferences.svelte.js";
import type { ReadingLine } from "../lib/diff-row-lookup.js";
import { DiffSelectionActions } from "../lib/diff-selection-actions.svelte.js";
import { DiffStaging } from "../lib/diff-staging.svelte.js";
import { showDiffViewMenu, type ViewToggle } from "../lib/diff-view-menu.js";
import { reportErrorToast } from "../lib/error-report.js";
import { findScope } from "../lib/find-scope.js";
import type { PressTarget } from "../lib/history-press.svelte.js";
import type { HunkCommands } from "../lib/hunk-commands.js";
import type { LineAuthor } from "../lib/line-author.js";
import { LineSelection } from "../lib/line-selection.svelte.js";
import { machineConnections } from "../lib/machine-connections.svelte.js";
import { type BlockSource, isMarkdownPath } from "../lib/markdown.js";
import type {
	ReviewComposerSession,
	ReviewComposerTarget,
} from "../lib/review-composer.svelte.js";
import type { ThreadEditorSession } from "../lib/review-editors.svelte.js";
import { tallyBadgeThreads } from "../lib/review-filter.js";
import { ShownDiff } from "../lib/shown-diff.svelte.js";
import type { ShownFile } from "../lib/shown-file.js";
import { SourceJump } from "../lib/source-jump.svelte.js";
import { ThreadFolds } from "../lib/thread-folds.svelte.js";
import { threadLocation } from "../lib/thread-location.js";
import type {
	ContentMode,
	LayoutMode,
	RenderMode,
	ReviewFilter,
} from "../lib/types.js";
import { UnfoldedDiff } from "../lib/unfolded-diff.svelte.js";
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
	/** What a comparison starts from, undefined outside one. */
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
let viewer = $state<DiffViewer | null>(null);
let renderedView = $state<RenderedDiff | null>(null);
let fullFileView = $state<FullFileView | null>(null);
const nav = $derived<DiffNav | null>(viewer?.nav() ?? null);

// One fold state for as long as the diff stays open, so a thread the reader
// folded, or a jump opened, stays that way across layouts, content modes and
// files, and under the no-changes note, which has no view of its own.
const folds = new ThreadFolds();
let collapsedFiles = $derived.by(() => {
	void sourceFiles;
	return new Set<string>();
});

const shown = new ShownDiff({
	repoPath: () => repoPath,
	kind: () => diffKind,
	commit: () => commitDetail,
	compareBaseOid: () => compareBaseOid,
	files: () => sourceFiles,
	selectedKey: () => selectedKey,
});
// A current-file view is the whole file by definition: there is no diff to show
// hunks of, so the user's hunk/full preference has nothing to choose between and
// the selection gestures full-file mode carries are the only ones that apply.
// The stored preference is left alone, so leaving this view restores it.
const effectiveContentMode = $derived(
	diffKind === "current_file" ? "full" : contentMode,
);

const unfolded = new UnfoldedDiff({
	files: () => sourceFiles,
	unfolds: () =>
		contentMode === "hunk" &&
		shown.file &&
		!shown.byteEscaped &&
		!shown.file.is_binary
			? shown.file
			: null,
	readWhole: () => onloadfullfile,
	onshift: (hunk, by) => selection.shift(hunk, by),
});
const fileDiffs = $derived(unfolded.files);

const takesComments = $derived(reviewAllowsComments && !shown.byteEscaped);
const isMerge = $derived((commitDetail?.parent_oids.length ?? 0) > 1);
const selection: LineSelection = new LineSelection({
	readLoaded: () => void [sourceFiles, unfolded.context],
	files: () => fileDiffs,
	selects: (line) => actions.selects(line),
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
	filePath: () => shown.path,
	files: () => fileDiffs,
	session: () => composerSession,
	target: () => composerTarget,
	reviewId: () => activeReviewId,
	readWhole,
	onclosed: clearSelection,
});
const actions = new DiffSelectionActions({
	selection,
	comments,
	kind: () => diffKind,
	sides: () => shown.sides,
	ignoreWhitespace: () => diffPreferences.ignoreWhitespace,
	takesComments: () => takesComments && !isMerge,
	onlinehistory: () => onlinehistory,
});
const staging = new DiffStaging({
	connections: machineConnections(),
	selection,
	repoPath: () => repoPath,
	kind: () => diffKind,
	files: () => sourceFiles,
	context: () => unfolded.context,
	options: () => diffPreferences.requestOptions(contentMode),
	onaction: (filePath, side) => onstagingaction?.(filePath, side),
});
const hunkCommands: HunkCommands = {
	get busy() {
		return staging.busy;
	},
	change: (action, part, { path, hunkIndex }) =>
		void staging.apply(action, { unit: part, path, hunkIndex }),
	comment: (part, place) =>
		part === "lines" ? commentOnSelection() : void comments.openOnHunk(place),
};
// A stash shown on its own is saved work the diff already names, so it leads to
// no change.
const authors = new DiffAuthors({
	preferences: () => diffPreferences,
	repoPath: () => repoPath,
	kind: () => diffKind,
	subject: () => shown.subject,
	files: () => sourceFiles,
	selected: () => shown.file,
	sides: () => shown.sides,
	showsChanges: () =>
		onopencredit !== undefined &&
		!(commitDetail?.is_stash === true && compareBaseOid == null),
	headCommit: () => headCommit,
	refreshToken: () => refreshToken,
});
const jump = new SourceJump({
	subject: () => shown.subject,
	files: () => fileDiffs,
	nav: () => nav,
	rendered: () =>
		diffPreferences.renderMode === "rendered" &&
		shown.path !== null &&
		isMarkdownPath(shown.path),
});
const renderMode = $derived(
	jump.showsSource || shown.byteEscaped ? "source" : diffPreferences.renderMode,
);

const diffComposer = $derived<DiffComposer | null>(
	comments.place && { place: comments.place, card: composerCard },
);
// The selected file's threads, counted by state for the badge in its header.
const selectedFileTally = $derived(
	shown.path === null
		? null
		: tallyBadgeThreads(
				viewComments.filter(
					(thread) => threadLocation(thread)?.path === shown.path,
				),
				reviewFilter,
			),
);
onDiffKeys({
	active: () => keysActive,
	letGo,
	comment: () => {
		if (!actions.canComment) return false;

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

function focusDiff() {
	panel
		.querySelector<HTMLElement>(".exact-virtual-viewport")
		?.focus({ preventScroll: true });
}

function openCredit(author: LineAuthor) {
	if (shown.version) onopencredit?.(author, shown.version);
}

function openBefore(author: LineAuthor) {
	if (shown.version) onopenbefore?.(author, shown.version);
}

function pressFileHistory() {
	if (shown.version) onfilehistory?.(shown.version);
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

/** Shows the actions on the source lines a block of a rendered document
 *  shows. */
function showBlockMenu(event: MouseEvent, source: BlockSource) {
	event.preventDefault();

	showBlockSourceMenu({
		show: () => jump.toBlock(source),
		copies: !(window.getSelection()?.isCollapsed ?? true),
	}).catch((error) => reportErrorToast(error, "Could not show the menu"));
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
	if (shown.path)
		void staging.apply(action, { unit: "file", path: shown.path });
}
</script>

{#snippet composerCard(placement: ComposerPlacement)}
	{#if comments.captured}
		{@const currentFile = comments.currentFileLines}
		{#key comments.mode}
			<CommentComposer
				captured={comments.captured}
				{placement}
				composerSession={comments.session}
				extendable={comments.stretches}
				{currentFile}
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
		selectedPath={shown.path}
		selectedStatus={shown.status}
		selectedOldPath={shown.file?.old_path ?? null}
		{diffKind}
		hunkOperationInFlight={staging.busy}
		ignoreWhitespace={diffPreferences.ignoreWhitespace}
		showInvisibles={diffPreferences.showInvisibles}
		wordWrap={diffPreferences.wordWrap}
		takesComments={reviewAllowsComments}
		byteEscapedPath={shown.byteEscaped}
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
		fileHistoryPending={shown.version === null}
		fileHistoryOpen={shown.version !== null && fileHistoryOpen(shown.version)}
		{backLabel}
		showsLines={!shown.file?.is_binary}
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
		bind:this={viewer}
		activeMatch={find?.currentMatch()}
		{folds}
		{keysActive}
		contentMode={effectiveContentMode}
		contextLines={diffPreferences.contextLines}
		layoutMode={diffPreferences.layoutMode}
		{renderMode}
		{fileDiffs}
		context={unfolded.context}
		{commitDetail}
		sides={shown.sides}
		subject={shown.subject}
		selectedPath={shown.path}
		{openAt}
		{diffKind}
		{emptyCommit}
		{loading}
		{payloadStale}
		{superseded}
		{loadError}
		{onretry}
		{hunkCommands}
		ignoreWhitespace={diffPreferences.ignoreWhitespace}
		onignorewhitespacechange={(ignore) =>
			diffPreferences.changeIgnoreWhitespace(ignore)}
		showInvisibles={diffPreferences.showInvisibles}
		wordWrap={diffPreferences.wordWrap}
		{selection}
		{isMerge}
		{collapsedFiles}
		bind:renderedView
		onfilecollapsetoggle={toggleFileCollapsed}
		selectionActions={actions.place}
		linesHistory={actions.linesHistory}
		onblockcontextmenu={showBlockMenu}
		credit={authors.credit}
		onopencredit={openCredit}
		blame={authors.blame}
		onopenbefore={onopenbefore && openBefore}
		{repoPath}
		{takesComments}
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
			subject={shown.subject}
			enabled={keysActive &&
				!renderedView &&
				!emptyCommit &&
				!loadError &&
				(loading ||
					fileDiffs.some((file) => !file.is_binary && file.hunks.length > 0))}
		/>
	</DiffViewer>
</div>
