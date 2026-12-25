<script lang="ts">
import type { Snippet } from "svelte";
import type { CommitDetail, FileDiff } from "../../lib/command-replies.js";
import type { DiffMatch } from "../../lib/diff/diff-find.js";
import type { ShownAuthors } from "../../lib/diff/diff-layout.svelte.js";
import type { DiffLoad } from "../../lib/diff/diff-load.js";
import type { DiffNav } from "../../lib/diff/diff-nav.js";
import {
	type HeldDiff,
	holdsContent,
	isSourcePane,
	paneOf,
} from "../../lib/diff/diff-pane.js";
import type { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import type { ReadingAnchor } from "../../lib/diff/diff-reading-place.svelte.js";
import type { DiffThreads } from "../../lib/diff/diff-threads.js";
import type { DiffHunks } from "../../lib/diff/hunk-layout.js";
import { ReadingHandoff } from "../../lib/diff/reading-handoff.svelte.js";
import type { PanelDiffKind } from "../../lib/files/diff-kind.js";
import type { ContentMode, RenderMode } from "../../lib/files/diff-modes.js";
import type { DiffSides } from "../../lib/files/diff-sides.js";
import type { ChangedFile } from "../../lib/files/shown-file.js";
import type { BlockSource } from "../../lib/markdown.js";
import {
	type DiffComposer,
	diffHoldsComposer,
} from "../../lib/review/composer-place.js";
import Button from "../../lib/ui/Button.svelte";
import FullFileView from "./FullFileView.svelte";
import HunkView from "./HunkView.svelte";
import ImageDiff from "./ImageDiff.svelte";
import NoChanges from "./NoChanges.svelte";
import RenderedDiff from "./RenderedDiff.svelte";
import type { LinesHistory } from "./SelectionActions.svelte";
import SplitView from "./SplitView.svelte";

interface Props {
	children: Snippet;
	activeMatch: DiffMatch | null;
	contentMode: ContentMode;
	preferences: DiffPreferences;
	renderMode: RenderMode;
	file: FileDiff | null;
	named: ChangedFile | null;
	commitDetail: CommitDetail | null;
	sides: DiffSides;
	subject: string;
	selectedPath: string | null;
	openAt: ReadingAnchor | null;
	diffKind: PanelDiffKind;
	emptyCommit: boolean;
	load: DiffLoad;
	hunks: DiffHunks;
	keysActive: boolean;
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
	linesHistory: LinesHistory;
	onblockcontextmenu: (event: MouseEvent, source: BlockSource) => void;
	authors: ShownAuthors;
	refreshToken: number;
}

let {
	children,
	activeMatch,
	contentMode,
	preferences,
	renderMode,
	file,
	named,
	commitDetail,
	sides,
	subject,
	selectedPath,
	openAt,
	diffKind,
	emptyCommit,
	load,
	hunks,
	keysActive,
	repoPath,
	takesComments,
	threads,
	composer,
	oncommentfullfile,
	onextendcomment,
	linesHistory,
	onblockcontextmenu,
	authors,
	refreshToken,
}: Props = $props();

let hunkView = $state<HunkView | null>(null);
let fullFileView = $state<FullFileView | null>(null);
let splitView = $state<SplitView | null>(null);
let renderedView = $state<RenderedDiff | null>(null);

export function nav(): DiffNav | null {
	return (hunkView ?? fullFileView ?? splitView)?.nav ?? null;
}

/** Whether it shows a file as the document it renders to, which has no lines. */
export function showsDocument(): boolean {
	return renderedView !== null;
}

export function step(direction: 1 | -1) {
	(nav() ?? renderedView)?.step(direction);
}

export function readingPlace(): ReadingAnchor {
	const lines = nav();

	return {
		line: lines?.readingLine() ?? null,
		thread: lines?.readingThread() ?? null,
		renderedTop: renderedView?.scrollTop() ?? null,
	};
}

export function hasSelection(): boolean {
	return fullFileView?.hasSelection() ?? false;
}

export function clearSelection() {
	fullFileView?.clearSelection();
}

const held = $derived<HeldDiff>({
	file,
	named,
	ofCommit: commitDetail !== null,
	selectedPath,
	stale: load.payloadStale,
});
const pane = $derived(
	paneOf({
		held,
		kind: diffKind,
		superseded: load.superseded,
		loading: load.loading,
		failed: load.error !== null,
		emptyCommit,
		contentMode,
		layoutMode: preferences.layoutMode,
		renderMode,
	}),
);

// Svelte hands a view its new props before it takes the view down, and the
// toolbar and the handoff read the view once more in between.
let lastDrawn: FileDiff | null = null;
const drawn = $derived.by(() => {
	lastDrawn = file ?? lastDrawn;
	return lastDrawn;
});

const reading = new ReadingHandoff({
	subject: () => subject,
	sourceView: () => (isSourcePane(pane) ? `${pane}:${contentMode}` : null),
	openAt: () => openAt,
	nav,
});
const startAt = $derived(holdsContent(held) ? reading.anchor : null);

const inlineComposer = $derived(
	composer !== null &&
		file !== null &&
		isSourcePane(pane) &&
		diffHoldsComposer(file, composer.place)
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
		{:else if pane === "rendered" && named}
			<RenderedDiff
				bind:this={renderedView}
				layoutMode={preferences.layoutMode}
				selectedPath={named.path}
				oldPath={named.old_path}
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
				<span>{load.error}</span>
				<Button data-testid="diff-retry" onclick={() => load.retry()}>
					Retry
				</Button>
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
		{:else if pane === "hunk" && drawn}
			<HunkView
				{activeMatch}
				bind:this={hunkView}
				{startAt}
				file={drawn}
				{diffKind}
				{preferences}
				{hunks}
				{authors}
				{repoPath}
				{takesComments}
				{threads}
				composer={inlineComposer}
			/>
		{:else if pane === "full" && drawn}
			<FullFileView
				{activeMatch}
				{authors}
				bind:this={fullFileView}
				{keysActive}
				{startAt}
				file={drawn}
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
		{:else if pane === "split" && drawn}
			<SplitView
				{activeMatch}
				bind:this={splitView}
				{startAt}
				{contentMode}
				file={drawn}
				{diffKind}
				{preferences}
				{hunks}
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
