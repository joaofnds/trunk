<script lang="ts">
import type { Snippet } from "svelte";
import type { CommitDetail, FileDiff } from "../../lib/command-replies.js";
import type { DiffMatch } from "../../lib/diff/diff-find.js";
import type { ShownAuthors } from "../../lib/diff/diff-layout.svelte.js";
import type { DiffNav } from "../../lib/diff/diff-nav.js";
import {
	type HeldDiff,
	holdsContent,
	isSourcePane,
	paneOf,
	selectedFile,
} from "../../lib/diff/diff-pane.js";
import type { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import type { ReadingAnchor } from "../../lib/diff/diff-reading-place.svelte.js";
import type { DiffThreads } from "../../lib/diff/diff-threads.js";
import type { HunkCommands } from "../../lib/diff/hunk-commands.js";
import type { HunkContext } from "../../lib/diff/hunk-context.svelte.js";
import type { SelectionActionsPlace } from "../../lib/diff/hunk-layout.js";
import type { SelectedLines } from "../../lib/diff/line-selection.svelte.js";
import { ReadingHandoff } from "../../lib/diff/reading-handoff.svelte.js";
import type { PanelDiffKind } from "../../lib/files/diff-kind.js";
import type { DiffSides } from "../../lib/files/diff-sides.js";
import type { BlockSource } from "../../lib/markdown.js";
import {
	type DiffComposer,
	diffHoldsComposer,
} from "../../lib/review/composer-place.js";
import type { ContentMode, RenderMode } from "../../lib/types.js";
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
	children: Snippet;
	activeMatch?: DiffMatch | null;
	contentMode: ContentMode;
	preferences: DiffPreferences;
	renderMode: RenderMode;
	fileDiffs: readonly FileDiff[];
	commitDetail: CommitDetail | null;
	sides: DiffSides;
	subject: string;
	selectedPath: string | null;
	openAt: ReadingAnchor | null;
	diffKind: PanelDiffKind;
	emptyCommit: boolean;
	loading: boolean;
	/** Unlike `loading`, what is mounted is the wrong shape, so it comes down
	 *  for the placeholder. */
	payloadStale: boolean;
	/** Takes down what a stale payload leaves up as well: a rendered file, an
	 *  empty commit's sign and a failure to load. */
	superseded: boolean;
	loadError: string | null;
	onretry?: () => void;
	hunkCommands: HunkCommands;
	selection: SelectedLines;
	isMerge: boolean;
	keysActive: boolean;
	collapsedFiles: ReadonlySet<string>;
	onfilecollapsetoggle: (path: string) => void;
	repoPath: string;
	takesComments: boolean;
	threads: DiffThreads;
	composer: DiffComposer | null;
	oncommentfullfile: (
		filePath: string,
		selectedIndices: ReadonlySet<number>,
	) => void;
	onextendcomment: (
		filePath: string,
		selectedIndices: ReadonlySet<number>,
	) => void;
	selectionActions: SelectionActionsPlace | null;
	linesHistory: LinesHistory;
	onblockcontextmenu: (event: MouseEvent, source: BlockSource) => void;
	authors: ShownAuthors;
	fullFileView?: FullFileView | null;
	renderedView?: RenderedDiff | null;
	refreshToken: number;
}

let {
	children,
	activeMatch = null,
	contentMode,
	preferences,
	renderMode,
	fileDiffs,
	context,
	commitDetail,
	sides,
	subject,
	selectedPath,
	openAt,
	diffKind,
	emptyCommit,
	loading,
	payloadStale,
	superseded,
	loadError,
	onretry,
	hunkCommands,
	selection,
	isMerge,
	keysActive,
	collapsedFiles,
	onfilecollapsetoggle,
	repoPath,
	takesComments,
	threads,
	composer,
	oncommentfullfile,
	onextendcomment,
	selectionActions,
	linesHistory,
	onblockcontextmenu,
	authors,
	fullFileView = $bindable(null),
	renderedView = $bindable(null),
	refreshToken,
}: Props = $props();

let hunkView = $state<HunkView | null>(null);
let splitView = $state<SplitView | null>(null);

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
		layoutMode: preferences.layoutMode,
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
	<!-- Never a scroller, since each view mounted here owns its own. `clip`,
	     not `hidden`: scrollIntoView can still move a hidden overflow, and
	     WebKit gives it a phantom scroll range. -->
	<div
		class="flex-1 overflow-clip min-h-0 relative @container overscroll-x-none"
	>
		{@render children()}
		{#if pane === "placeholder"}
			{@render note("Select a file or commit to view its diff")}
		{:else if pane === "empty-commit"}
			{@render note("This commit has no changes")}
		{:else if pane === "rendered" && file}
			<RenderedDiff
				bind:this={renderedView}
				layoutMode={preferences.layoutMode}
				selectedPath={file.path}
				oldPath={file.old_path}
				{sides}
				{repoPath}
				{contentMode}
				contextLines={preferences.contextLines}
				ignoreWhitespace={preferences.ignoreWhitespace}
				wordWrap={preferences.wordWrap}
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
				ignoreWhitespace={preferences.ignoreWhitespace}
				onshowwhitespace={() => preferences.changeIgnoreWhitespace(false)}
				path={selectedPath}
				{threads}
				{repoPath}
			/>
		{:else if pane === "hunk"}
			<HunkView
				{context}
				{activeMatch}
				bind:this={hunkView}
				{startAt}
				{fileDiffs}
				{selectedPath}
				{diffKind}
				{hunkCommands}
				{preferences}
				{selection}
				{isMerge}
				{collapsedFiles}
				{onfilecollapsetoggle}
				{selectionActions}
				{authors}
				{repoPath}
				{takesComments}
				{threads}
				composer={inlineComposer}
			/>
		{:else if pane === "full"}
			<FullFileView
				{activeMatch}
				{authors}
				bind:this={fullFileView}
				{keysActive}
				{startAt}
				{fileDiffs}
				{preferences}
				{repoPath}
				{diffKind}
				{oncommentfullfile}
				{linesHistory}
				{onextendcomment}
				{takesComments}
				{threads}
				composer={inlineComposer}
			/>
		{:else}
			<SplitView
				{context}
				{activeMatch}
				bind:this={splitView}
				{startAt}
				{contentMode}
				{fileDiffs}
				{selectedPath}
				{diffKind}
				{hunkCommands}
				{preferences}
				{selection}
				{isMerge}
				{collapsedFiles}
				{onfilecollapsetoggle}
				{selectionActions}
				{authors}
				{repoPath}
				{takesComments}
				{threads}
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
