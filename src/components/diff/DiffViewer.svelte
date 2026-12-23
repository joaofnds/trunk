<script lang="ts">
import type { Snippet } from "svelte";
import type {
	CommitDetail,
	FileDiff,
	Thread,
} from "../../lib/command-replies.js";
import type { DiffMatch } from "../../lib/diff/diff-find.js";
import type { DiffNav } from "../../lib/diff/diff-nav.js";
import {
	type HeldDiff,
	holdsContent,
	isSourcePane,
	paneOf,
	selectedFile,
} from "../../lib/diff/diff-pane.js";
import type { ReadingAnchor } from "../../lib/diff/diff-reading-place.svelte.js";
import type { DiffSides } from "../../lib/diff/diff-sides.js";
import type { HunkCommands } from "../../lib/diff/hunk-commands.js";
import type { HunkContext } from "../../lib/diff/hunk-context.svelte.js";
import type { SelectionActionsPlace } from "../../lib/diff/hunk-layout.js";
import type { SelectedLines } from "../../lib/diff/line-selection.svelte.js";
import { ReadingHandoff } from "../../lib/diff/reading-handoff.svelte.js";
import type { BlameColumn } from "../../lib/history/blame-column.svelte.js";
import type { LineAuthor } from "../../lib/history/line-author.js";
import type { LineCredit } from "../../lib/history/line-credit.svelte.js";
import type { BlockSource } from "../../lib/markdown.js";
import type { PanelDiffKind } from "../../lib/review/comment-matching.js";
import {
	type DiffComposer,
	diffHoldsComposer,
} from "../../lib/review/composer-place.js";
import type { ThreadEditorSession } from "../../lib/review/review-editors.svelte.js";
import { filterThreads } from "../../lib/review/review-filter.js";
import type { ThreadFolds } from "../../lib/review/thread-folds.svelte.js";
import { threadLocation } from "../../lib/review/thread-location.js";
import type {
	ContentMode,
	LayoutMode,
	RenderMode,
	ReviewFilter,
} from "../../lib/types.js";
import Button from "../../lib/ui/Button.svelte";
import FullFileView from "./FullFileView.svelte";
import HunkView from "./HunkView.svelte";
import ImageDiff from "./ImageDiff.svelte";
import NoChanges from "./NoChanges.svelte";
import RenderedDiff from "./RenderedDiff.svelte";
import type { LinesHistory } from "./SelectionActions.svelte";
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
	sides: DiffSides;
	/** What the diff is of, as one value. A view opens another subject at its
	 *  top. */
	subject: string;
	selectedPath: string | null;
	/** Where another file or commit opens, in place of its top. */
	openAt?: ReadingAnchor | null;
	diffKind: PanelDiffKind;
	emptyCommit?: boolean;
	loading: boolean;
	/** The payload on screen answers a different content mode than the one asked
	 *  for. Unlike `loading`, it means what is mounted is the wrong shape, so it
	 *  comes down for the placeholder rather than staying up. */
	payloadStale?: boolean;
	/** The window has come to speak of another commit than the one this pane
	 *  shows, so whatever is mounted comes down for the placeholder: a rendered
	 *  file, the sign of an empty commit and a failure to load as well, none of
	 *  which a stale payload hides. */
	superseded?: boolean;
	loadError?: string | null;
	onretry?: () => void;
	hunkCommands: HunkCommands;
	ignoreWhitespace: boolean;
	onignorewhitespacechange: (ignore: boolean) => void;
	showInvisibles: boolean;
	wordWrap: boolean;
	/** The lines selected in one of the hunks. */
	selection: SelectedLines;
	isMerge: boolean;
	/** Whether the mounted view's window keys act, as for the panel holding it. */
	keysActive: boolean;
	collapsedFiles: Set<string>;
	onfilecollapsetoggle: (path: string) => void;
	repoPath: string;
	takesComments: boolean;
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
	/** Lists the commits that changed the lines selected in the whole file. */
	linesHistory?: LinesHistory;
	/** Asks for the actions on the source lines a block of a rendered document
	 *  shows, from its context menu. */
	onblockcontextmenu?: (event: MouseEvent, source: BlockSource) => void;
	/** Who last changed the line the reader clicks, or null where the diff
	 *  credits no line. */
	credit: LineCredit | null;
	onopencredit: (author: LineAuthor) => void;
	onopenbefore?: (author: LineAuthor) => void;
	/** Who last changed each line of one file, beside its line numbers, or
	 *  null where the diff offers no column. */
	blame?: BlameColumn | null;
	fullFileView?: FullFileView | null;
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
	sides,
	subject,
	selectedPath,
	openAt = null,
	diffKind,
	emptyCommit = false,
	loading,
	payloadStale = false,
	superseded = false,
	loadError = null,
	onretry,
	hunkCommands,
	ignoreWhitespace,
	onignorewhitespacechange,
	showInvisibles,
	wordWrap,
	selection,
	isMerge,
	keysActive,
	collapsedFiles,
	onfilecollapsetoggle,
	repoPath,
	takesComments,
	reviewFilter,
	viewComments = [],
	editorSessionForThread,
	composer = null,
	folds,
	oncommentfullfile,
	onextendcomment,
	selectionActions,
	linesHistory,
	onblockcontextmenu,
	credit,
	onopencredit,
	onopenbefore,
	blame = null,
	fullFileView = $bindable(null),
	renderedView = $bindable(null),
	refreshToken = 0,
}: Props = $props();

let hunkView = $state<HunkView | null>(null);
let splitView = $state<SplitView | null>(null);

/** Moves around the mounted layout of the source, or null when none is. */
export function nav(): DiffNav | null {
	return (hunkView ?? fullFileView ?? splitView)?.nav ?? null;
}

const held = $derived<HeldDiff>({
	files: fileDiffs,
	ofCommit: commitDetail !== null,
	selectedPath,
	stale: payloadStale,
});
const file = $derived(selectedFile(held));
const pane = $derived(
	paneOf({
		held,
		kind: diffKind,
		superseded,
		loading,
		failed: Boolean(loadError),
		emptyCommit,
		contentMode,
		layoutMode,
		renderMode,
	}),
);

const reading = new ReadingHandoff({
	subject: () => subject,
	sourceView: () => (isSourcePane(pane) ? `${pane}:${contentMode}` : null),
	openAt: () => openAt,
	nav,
});
const startAt = $derived(holdsContent(held) ? reading.anchor : null);

const threadsWithoutDiff = $derived(
	pane === "no-changes"
		? filterThreads(
				viewComments.filter(
					(thread) => threadLocation(thread)?.path === selectedPath,
				),
				reviewFilter,
			)
		: [],
);

// Source puts the composer below the last line of its range. Rendered Markdown
// places it from its own block projection. Both can fall back to the footer.
const inlineComposer = $derived(
	composer !== null &&
		isSourcePane(pane) &&
		diffHoldsComposer(fileDiffs, composer.place, collapsedFiles)
		? composer
		: null,
);
</script>

{#snippet note(text: string)}
	<div
		class="h-full flex items-center justify-center text-text-muted text-body"
	>
		{text}
	</div>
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
	     scroll range the size of the rendered pane's content. -->
	<div
		class="flex-1 overflow-clip min-h-0 relative @container overscroll-x-none"
	>
		{@render children?.()}
		{#if pane === "placeholder"}
			{@render note("Select a file or commit to view its diff")}
		{:else if pane === "empty-commit"}
			{@render note("This commit has no changes")}
		{:else if pane === "rendered" && file}
			<RenderedDiff
				bind:this={renderedView}
				{layoutMode}
				selectedPath={file.path}
				oldPath={file.old_path}
				{sides}
				{repoPath}
				{contentMode}
				{contextLines}
				{ignoreWhitespace}
				{wordWrap}
				{startAt}
				{refreshToken}
				composer={composer ? { ...composer, footer: composerFooter } : null}
				{onblockcontextmenu}
			/>
		{:else if pane === "image" && file}
			<ImageDiff
				{repoPath}
				{file}
				before={diffKind === "current_file" ? null : sides.before}
				after={sides.after}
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
			{@render note("Loading diff…")}
		{:else if pane === "no-changes"}
			<NoChanges
				{file}
				{ignoreWhitespace}
				onshowwhitespace={() => onignorewhitespacechange(false)}
				threads={threadsWithoutDiff}
				{repoPath}
				{folds}
				{editorSessionForThread}
			/>
		{:else if pane === "hunk"}
			<HunkView
				{context}
				{activeMatch}
				{folds}
				bind:this={hunkView}
				{startAt}
				{fileDiffs}
				{selectedPath}
				{diffKind}
				{hunkCommands}
				{showInvisibles}
				{wordWrap}
				{selection}
				{isMerge}
				{collapsedFiles}
				{onfilecollapsetoggle}
				{selectionActions}
				{credit}
				{onopencredit}
				{onopenbefore}
				{blame}
				{repoPath}
				{takesComments}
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
				bind:this={splitView}
				{startAt}
				{contentMode}
				{fileDiffs}
				{selectedPath}
				{diffKind}
				{hunkCommands}
				{showInvisibles}
				{wordWrap}
				{selection}
				{isMerge}
				{collapsedFiles}
				{onfilecollapsetoggle}
				{selectionActions}
				{credit}
				{onopencredit}
				{onopenbefore}
				{blame}
				{repoPath}
				{takesComments}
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
