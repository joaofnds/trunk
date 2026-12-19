<script lang="ts">
import { type Snippet, untrack } from "svelte";
import { isImagePath } from "../../lib/binary-file.js";
import type { BlameColumn } from "../../lib/blame-column.svelte.js";
import type { LineSide } from "../../lib/blame-target.js";
import type { PanelDiffKind } from "../../lib/comment-matching.js";
import type { DiffMatch } from "../../lib/diff-find.js";
import type { DiffNav } from "../../lib/diff-nav.js";
import {
	type DiffComposer,
	diffHoldsComposer,
	type ReadingLine,
} from "../../lib/diff-rows.js";
import type { HunkContext } from "../../lib/hunk-context.svelte.js";
import type { LineAuthor } from "../../lib/line-author.js";
import type { LineCredit } from "../../lib/line-credit.svelte.js";
import { type BlockSource, isMarkdownPath } from "../../lib/markdown.js";
import { afterRev, beforeRev } from "../../lib/rev-spec.js";
import type { ThreadEditorSession } from "../../lib/review-editors.svelte.js";
import { filterThreads } from "../../lib/review-filter.js";
import type { ThreadFolds } from "../../lib/thread-folds.svelte.js";
import type {
	CommitDetail,
	ContentMode,
	DiffLine,
	FileDiff,
	LayoutMode,
	RenderMode,
	ReviewFilter,
	Thread,
} from "../../lib/types.js";
import Button from "../../lib/ui/Button.svelte";
import type { ReadingAnchor } from "../../lib/virtualized-diff.svelte.js";
import ReviewEmpty from "../review/ReviewEmpty.svelte";
import FullFileView from "./FullFileView.svelte";
import HunkView from "./HunkView.svelte";
import ImageDiff from "./ImageDiff.svelte";
import InlineThread from "./InlineThread.svelte";
import RenderedDiff from "./RenderedDiff.svelte";
import type {
	CharactersHistory,
	LinesHistory,
	SelectionActionsPlace,
} from "./SelectionActions.svelte";
import SplitView from "./SplitView.svelte";

interface Props {
	context?: HunkContext;
	children?: Snippet;
	activeMatch?: DiffMatch | null;
	contentMode: ContentMode;
	contextLines: number;
	layoutMode: LayoutMode;
	renderMode: RenderMode;
	fileDiffs: FileDiff[];
	commitDetail: CommitDetail | null;
	// Set only for a compare selection; forwarded to RenderedDiff so its before
	// side matches the rev the file list's rename pairing was computed against
	// (TRUNK-163).
	compareBaseOid?: string | null;
	selectedPath: string | null;
	/** The line of the file's new side another file or commit opens at, in
	 *  place of its top. */
	openAtLine?: number | null;
	diffKind: PanelDiffKind;
	emptyCommit?: boolean;
	loading: boolean;
	/** The payload on screen answers a different content mode than the one asked
	 *  for. Unlike `loading`, it means what is mounted is the wrong shape, so it
	 *  comes down for the placeholder rather than staying up (TRUNK-232). */
	payloadStale?: boolean;
	/** The window has come to speak of another commit than the one this pane
	 *  shows, so whatever is mounted comes down for the placeholder: a rendered
	 *  file, the sign of an empty commit and a failure to load as well, none of
	 *  which a stale payload hides. */
	superseded?: boolean;
	loadError?: string | null;
	onretry?: () => void;
	hunkOperationInFlight: boolean;
	ignoreWhitespace: boolean;
	onignorewhitespacechange: (ignore: boolean) => void;
	showInvisibles: boolean;
	wordWrap: boolean;
	selectedHunkKey: string | null;
	selectedLineIndices: Set<number>;
	selectedCount: number;
	selectedChangeCount: number;
	isMerge: boolean;
	/** Whether the mounted view's window keys act, as for the panel holding it. */
	keysActive: boolean;
	collapsedFiles: Set<string>;
	onfilecollapsetoggle: (path: string) => void;
	onlineclick: (
		filePath: string,
		hunkIdx: number,
		lineIndex: number,
		hunkLines: DiffLine[],
		e: MouseEvent,
	) => void;
	onlinemousedown: (
		filePath: string,
		hunkIdx: number,
		lineIndex: number,
		hunkLines: DiffLine[],
		e: MouseEvent,
	) => void;
	onstagehunk: (filePath: string, hunkIndex: number) => void;
	onunstagehunk: (filePath: string, hunkIndex: number) => void;
	ondiscardhunk: (filePath: string, hunkIndex: number) => void;
	onstagelines: (filePath: string, hunkIndex: number) => void;
	onunstagelines: (filePath: string, hunkIndex: number) => void;
	ondiscardlines: (filePath: string, hunkIndex: number) => void;
	oncommentlines: (filePath: string, hunkIndex: number) => void;
	oncommenthunk: (filePath: string, hunkIndex: number) => void;
	commitOid: string;
	repoPath: string;
	takesComments: boolean;
	/** Whether a press on a line's number selects the line. */
	selectsLine: (line: DiffLine) => boolean;
	reviewFilter: ReviewFilter;
	viewComments?: Thread[];
	editorSessionForThread?: (thread: Thread) => ThreadEditorSession;
	/** The open comment composer, if any. */
	composer?: DiffComposer | null;
	/** Which threads are folded, in every view and under the no-changes note. */
	folds: ThreadFolds;
	oncommentfullfile: (filePath: string, selectedIndices: Set<number>) => void;
	onextendcomment?: (filePath: string, selectedIndices: Set<number>) => void;
	/** Where the selection's actions sit, or null while it shows none. */
	selectionActions: SelectionActionsPlace | null;
	oncommentselection: () => void;
	/** Lists the commits that changed the lines selected in a hunk. */
	onhistoryselection: () => void;
	/** Lists the commits that changed the lines selected in the whole file. */
	linesHistory?: LinesHistory;
	/** Follows the characters the text selection holds in a line's code, or
	 *  null where the diff follows none. */
	charactersHistory?: CharactersHistory | null;
	/** Asks for the actions on the source lines a block of a rendered document
	 *  shows, from its context menu. */
	onblockcontextmenu?: (
		event: MouseEvent,
		file: FileDiff,
		source: BlockSource,
	) => void;
	/** Who last changed the line the reader clicks, or null where the diff
	 *  credits no line. */
	credit: LineCredit | null;
	onopencredit: (author: LineAuthor) => void;
	onopenbefore?: (author: LineAuthor) => void;
	/** Who last changed each line of one file, beside its line numbers, or
	 *  null where the diff offers no column. */
	blame?: BlameColumn | null;
	/** The half the blame column credits in the split layout. */
	blameHalf?: LineSide;
	/** Shows the change that last touched a run of the column's lines. */
	onopenchange?: (author: LineAuthor) => void;
	fullFileView?: import("./FullFileView.svelte").default | null;
	/** Set by the mounted virtualized view, null when none is. */
	diffNav?: DiffNav | null;
	renderedView?: RenderedDiff | null;
	refreshToken?: number;
}

let {
	children,
	activeMatch = null,
	contentMode,
	contextLines,
	layoutMode,
	renderMode,
	fileDiffs,
	context,
	commitDetail,
	compareBaseOid,
	selectedPath,
	openAtLine = null,
	diffKind,
	emptyCommit = false,
	loading,
	payloadStale = false,
	superseded = false,
	loadError = null,
	onretry,
	hunkOperationInFlight,
	ignoreWhitespace,
	onignorewhitespacechange,
	showInvisibles,
	wordWrap,
	selectedHunkKey,
	selectedLineIndices,
	selectedCount,
	selectedChangeCount,
	isMerge,
	keysActive,
	collapsedFiles,
	onfilecollapsetoggle,
	onlineclick,
	onlinemousedown,
	onstagehunk,
	onunstagehunk,
	ondiscardhunk,
	onstagelines,
	onunstagelines,
	ondiscardlines,
	oncommentlines,
	oncommenthunk,
	commitOid,
	repoPath,
	takesComments,
	selectsLine,
	reviewFilter,
	viewComments = [],
	editorSessionForThread,
	composer = null,
	folds,
	oncommentfullfile,
	onextendcomment,
	selectionActions,
	oncommentselection,
	onhistoryselection,
	linesHistory,
	charactersHistory = null,
	onblockcontextmenu,
	credit,
	onopencredit,
	onopenbefore,
	blame = null,
	blameHalf = "new",
	onopenchange,
	fullFileView = $bindable(null),
	diffNav = $bindable(null),
	renderedView = $bindable(null),
	refreshToken = 0,
}: Props = $props();

// The rendered view reads a renamed file's before side by its old name, which
// only this list knows. Until it holds the selected path the pairing is unknown
// rather than absent: selection and the list land on separate clocks in the
// staging path, and fetching on the gap renders a staged rename as all added
// before the correcting fetch arrives (TRUNK-162).
const selectedFileDiff = $derived(
	fileDiffs.find((f) => f.path === selectedPath),
);

// Whether the pane holds content that answers what is being asked for, which is
// what lets a refresh keep it on screen instead of tearing it out for the length
// of the fetch. Two ways it can fail to answer: the caller has marked the
// payload stale, meaning it is the shape of a content mode nobody wants any
// more; or a path is selected and the list does not hold that path's diff yet,
// which is a selection still in flight rather than a refresh. A commit view
// selects no single path, so the whole list is its content.
const hasContent = $derived(
	!payloadStale &&
		(selectedPath !== null
			? isLoaded(selectedFileDiff)
			: fileDiffs.length > 0 || commitDetail !== null),
);

// What the pane shows, in the order the cases take precedence.
const pane = $derived.by(() => {
	if (superseded) return "loading";
	if (
		fileDiffs.length === 0 &&
		commitDetail === null &&
		!loading &&
		!payloadStale &&
		!loadError
	)
		return "placeholder";
	if (emptyCommit) return "empty-commit";
	if (
		renderMode === "rendered" &&
		selectedPath &&
		isMarkdownPath(selectedPath) &&
		selectedFileDiff
	)
		return "rendered";
	if (loadError) return "error";
	if ((loading || payloadStale) && !hasContent) return "loading";
	if (selectedFileDiff && !isLoaded(selectedFileDiff)) return "no-changes";
	if (
		selectedFileDiff?.is_binary &&
		!selectedFileDiff.path_bytes &&
		!selectedFileDiff.old_path_bytes &&
		isImagePath(selectedFileDiff.path)
	)
		return "image";
	// A thread can follow a commit through an amend that drops its file, and
	// the jump to it then selects a file the commit's list does not hold.
	if (diffKind === "commit" && selectedPath !== null && !selectedFileDiff)
		return "no-changes";
	if (layoutMode === "inline") return contentMode === "hunk" ? "hunk" : "full";
	return "split";
});

// Read the outgoing view before it updates or unmounts. A mode change carries
// its reading line over once the new rows arrive. A subject change explicitly
// starts at the line it is asked to open at, or at the top, since cached rows
// can reuse the same viewport.
let readingAnchor = $state.raw<ReadingAnchor | null>(null);
let shownView: string | null = null;
let shownSubject: string | null = null;
$effect.pre(() => {
	const subject = JSON.stringify([
		repoPath,
		diffKind,
		diffKind === "commit" ? commitOid : null,
		{ compareBaseOid },
		selectedPath,
	]);
	const view =
		pane === "hunk" || pane === "full" || pane === "split"
			? `${pane}:${contentMode}`
			: null;
	untrack(() => {
		if (shownSubject !== null && subject !== shownSubject) {
			readingAnchor = { line: openingLine() };
		} else if (view !== shownView && shownView !== null) {
			const outgoing = diffNav ?? fullFileView;
			const line = outgoing?.readingLine() ?? null;
			const thread = outgoing?.readingThread();
			readingAnchor = { line, thread };
		}
		shownSubject = subject;
		shownView = view;
	});
});

function openingLine(): ReadingLine | null {
	if (openAtLine === null || selectedPath === null) return null;

	return { path: selectedPath, oldLine: null, newLine: openAtLine };
}

const imageBefore = $derived(
	diffKind === "current_file"
		? null
		: beforeRev(diffKind, commitDetail?.parent_oids[0] ?? null, compareBaseOid),
);

const startAt = $derived(hasContent ? readingAnchor : null);

// The selected file's threads, drawn under the no-changes note since no line
// of a diff is there to hang them on.
const threadsWithoutDiff = $derived(
	pane === "no-changes"
		? filterThreads(
				viewComments.filter(
					(thread) =>
						thread.anchor?.file_path === selectedPath ||
						thread.content_pin?.file_path === selectedPath,
				),
				reviewFilter,
			)
		: [],
);

// Source puts the composer below the last line of its range. Rendered Markdown
// places it from its own block projection. Both can fall back to the footer.
const inlineComposer = $derived(
	composer !== null &&
		(pane === "hunk" || pane === "full" || pane === "split") &&
		diffHoldsComposer(fileDiffs, composer.place, collapsedFiles)
		? composer
		: null,
);

// A commit's file list arrives as one hunkless entry per file before any of
// them is fetched, so a hunkless entry is metadata rather than content. A
// binary file carries no hunks either and is content all the same.
function isLoaded(diff: FileDiff | undefined): boolean {
	return diff !== undefined && (diff.hunks.length > 0 || diff.is_binary);
}
</script>

{#snippet showWhitespace()}
	<Button size="base" onclick={() => onignorewhitespacechange(false)}
		>Show whitespace changes</Button
	>
{/snippet}

{#snippet composerFooter(card: DiffComposer["card"])}
	<div class="composer-footer">{@render card("footer")}</div>
{/snippet}

<div class="flex min-h-0 flex-1 flex-col">
	<!-- Every view mounted here owns its own scroller, so this wrapper must never be
	     one: two scrollers on the same axis give the wheel two places to go, and a
	     reader who reaches the end of the inner one drags it up out of the window.
	     `clip`, not `hidden`: a hidden overflow is still a scroll container that
	     scrollIntoView and scroll chaining can move, and WebKit hands it a phantom
	     scroll range the size of the rendered pane's content (TRUNK-127). -->
	<div
		class="flex-1 overflow-clip min-h-0 relative @container overscroll-x-none"
	>
		{@render children?.()}
		{#if pane === "placeholder"}
			<div
				class="flex-1 flex items-center justify-center text-text-muted text-body"
			>
				Select a file or commit to view its diff
			</div>
		{:else if pane === "empty-commit"}
			<div
				class="flex-1 flex items-center justify-center text-text-muted text-body"
			>
				This commit has no changes
			</div>
		{:else if pane === "rendered" && selectedPath && selectedFileDiff}
			<RenderedDiff
				bind:this={renderedView}
				{layoutMode}
				{selectedPath}
				oldPath={selectedFileDiff.old_path}
				{diffKind}
				{commitOid}
				{repoPath}
				{commitDetail}
				{compareBaseOid}
				{contentMode}
				{contextLines}
				{ignoreWhitespace}
				{wordWrap}
				{refreshToken}
				composer={composer ? { ...composer, footer: composerFooter } : null}
				onblockcontextmenu={onblockcontextmenu &&
					((event, source) =>
						onblockcontextmenu(event, selectedFileDiff, source))}
			/>
		{:else if pane === "image" && selectedFileDiff}
			<ImageDiff
				{repoPath}
				file={selectedFileDiff}
				before={imageBefore}
				after={afterRev(diffKind, commitOid)}
				version={refreshToken}
			/>
		{:else if pane === "error"}
			<div
				class="h-full flex flex-col items-center justify-center gap-2 text-text-muted text-body"
			>
				<span>Could not load diff</span>
				<span>{loadError}</span>
				{#if onretry}
					<Button data-testid="diff-retry" onclick={onretry}>Retry</Button>
				{/if}
			</div>
		{:else if pane === "loading"}
			<div
				class="h-full flex items-center justify-center text-text-muted text-body"
			>
				Loading diff…
			</div>
		{:else if pane === "no-changes"}
			<div
				class="h-full grid content-center-safe overflow-y-auto"
				data-thread-scroll
			>
				<!-- Without this, a rename with nothing in its content to show reads as a
				     diff that failed to load. A path has no spaces to wrap at, so the line
				     may break anywhere rather than run out of the box. -->
				{#if selectedFileDiff?.status === "Renamed" &&
					selectedFileDiff.old_path}
					<ReviewEmpty
						title="Renamed without changes"
						actions={ignoreWhitespace ? showWhitespace : undefined}
					>
						<p class="wrap-anywhere">
							This file's content matches
							{selectedFileDiff.old_path}{ignoreWhitespace
								? " once whitespace is ignored"
								: ""}.
						</p>
					</ReviewEmpty>
				{:else if selectedFileDiff && ignoreWhitespace}
					<ReviewEmpty title="No changes to show" actions={showWhitespace}>
						<p>Nothing is left to show with whitespace ignored.</p>
					</ReviewEmpty>
				{:else}
					<ReviewEmpty title="No changes to show">
						<p>This file has no diff here.</p>
					</ReviewEmpty>
				{/if}
				{#if threadsWithoutDiff.length > 0}
					<div class="flex flex-col gap-2 p-2">
						{#each threadsWithoutDiff as thread (thread.id)}
							<InlineThread
								{thread}
								{repoPath}
								{folds}
								{editorSessionForThread}
							/>
						{/each}
					</div>
				{/if}
			</div>
		{:else if pane === "hunk"}
			<HunkView
				{context}
				{activeMatch}
				{folds}
				bind:this={diffNav}
				{startAt}
				{fileDiffs}
				{selectedPath}
				{diffKind}
				{hunkOperationInFlight}
				{showInvisibles}
				{wordWrap}
				{selectedHunkKey}
				{selectedLineIndices}
				{selectedCount}
				{selectedChangeCount}
				{isMerge}
				{collapsedFiles}
				{onfilecollapsetoggle}
				{onlineclick}
				{onlinemousedown}
				{onstagehunk}
				{onunstagehunk}
				{ondiscardhunk}
				{onstagelines}
				{onunstagelines}
				{ondiscardlines}
				{oncommentlines}
				{oncommenthunk}
				{selectionActions}
				{oncommentselection}
				{onhistoryselection}
				{charactersHistory}
				{credit}
				{onopencredit}
				{onopenbefore}
				{blame}
				{onopenchange}
				{repoPath}
				{takesComments}
				{selectsLine}
				{reviewFilter}
				{viewComments}
				{editorSessionForThread}
				composer={inlineComposer}
			/>
		{:else if pane === "full"}
			<FullFileView
				{activeMatch}
				{folds}
				{credit}
				{onopencredit}
				{onopenbefore}
				{blame}
				{onopenchange}
				bind:this={fullFileView}
				{keysActive}
				{startAt}
				{fileDiffs}
				{showInvisibles}
				{wordWrap}
				{repoPath}
				{diffKind}
				{oncommentfullfile}
				{linesHistory}
				{charactersHistory}
				{onextendcomment}
				{takesComments}
				{reviewFilter}
				{viewComments}
				{editorSessionForThread}
				composer={inlineComposer}
			/>
		{:else}
			<SplitView
				{context}
				{activeMatch}
				{folds}
				bind:this={diffNav}
				{startAt}
				{contentMode}
				{fileDiffs}
				{selectedPath}
				{diffKind}
				{hunkOperationInFlight}
				{showInvisibles}
				{wordWrap}
				{selectedHunkKey}
				{selectedLineIndices}
				{selectedCount}
				{selectedChangeCount}
				{isMerge}
				{collapsedFiles}
				{onfilecollapsetoggle}
				{onlineclick}
				{onlinemousedown}
				{onstagehunk}
				{onunstagehunk}
				{ondiscardhunk}
				{onstagelines}
				{onunstagelines}
				{ondiscardlines}
				{oncommentlines}
				{oncommenthunk}
				{selectionActions}
				{oncommentselection}
				{onhistoryselection}
				{charactersHistory}
				{credit}
				{onopencredit}
				{onopenbefore}
				{blame}
				{blameHalf}
				{onopenchange}
				{repoPath}
				{takesComments}
				{selectsLine}
				{reviewFilter}
				{viewComments}
				{editorSessionForThread}
				composer={inlineComposer}
			/>
		{/if}
	</div>
	{#if composer && !inlineComposer && pane !== "rendered"}
		{@render composerFooter(composer.card)}
	{/if}
</div>

<style>
.composer-footer {
	flex: none;
	max-height: calc(100% - 10 * var(--u));
	overflow: auto;
	overscroll-behavior: contain;
}
</style>
