<script lang="ts">
import type { Snippet } from "svelte";
import type { FileDiff } from "../../lib/command-replies.js";
import type { DiffMatch } from "../../lib/diff/diff-find.js";
import type { ShownAuthors } from "../../lib/diff/diff-layout.svelte.js";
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
import type { PanelDiff } from "../../lib/diff/panel-diff.js";
import { ReadingHandoff } from "../../lib/diff/reading-handoff.svelte.js";
import type { ShownDiff } from "../../lib/diff/shown-diff.svelte.js";
import type { ContentMode, RenderMode } from "../../lib/files/diff-modes.js";
import type { BlockSource } from "../../lib/markdown.js";
import {
	type DiffComposer,
	diffHoldsComposer,
} from "../../lib/review/composer-place.js";
import Button from "../../lib/ui/Button.svelte";
import PaneMessage from "../../lib/ui/PaneMessage.svelte";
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
	diff: Pick<
		PanelDiff,
		| "commitDetail"
		| "emptyCommit"
		| "error"
		| "loading"
		| "retry"
		| "superseded"
	>;
	/** Holds more of the file than `diff` once a hunk is unfolded. */
	file: FileDiff | null;
	shown: Pick<
		ShownDiff,
		"kind" | "named" | "path" | "sides" | "stale" | "subject"
	>;
	openAt: ReadingAnchor | null;
	hunks: DiffHunks;
	keysActive: boolean;
	repoPath: string;
	takesComments: boolean;
	threads: DiffThreads;
	composer: DiffComposer | null;
	oncommentfullfile: (selectedIndices: ReadonlySet<number>) => void;
	onextendcomment: (selectedIndices: ReadonlySet<number>) => void;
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
	diff,
	file,
	shown,
	openAt,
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
	named: shown.named,
	ofCommit: diff.commitDetail !== null,
	selectedPath: shown.path,
	stale: shown.stale,
});
const pane = $derived(
	paneOf({
		held,
		kind: shown.kind,
		superseded: diff.superseded,
		loading: diff.loading,
		failed: diff.error !== null,
		emptyCommit: diff.emptyCommit,
		contentMode,
		layoutMode: preferences.layoutMode.value,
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
	subject: () => shown.subject,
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

{#snippet composerFooter(card: DiffComposer["card"])}
	<div data-testid="composer-footer" class="composer-footer"
		>{@render card("footer")}</div
	>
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
			<PaneMessage>Select a file or commit to view its diff</PaneMessage>
		{:else if pane === "empty-commit"}
			<PaneMessage>This commit has no changes</PaneMessage>
		{:else if pane === "rendered" && shown.named}
			<RenderedDiff
				bind:this={renderedView}
				layoutMode={preferences.layoutMode.value}
				selectedPath={shown.named.path}
				oldPath={shown.named.old_path}
				sides={shown.sides}
				{repoPath}
				{contentMode}
				contextLines={preferences.contextLines.value}
				ignoreWhitespace={preferences.ignoreWhitespace.value}
				wordWrap={preferences.wordWrap.value}
				{startAt}
				{refreshToken}
				composer={composer ? { ...composer, footer: composerFooter } : null}
				{onblockcontextmenu}
			/>
		{:else if pane === "image" && file}
			<ImageDiff
				{repoPath}
				{file}
				before={shown.kind === "current_file" ? null : shown.sides.before}
				after={shown.sides.after}
				version={refreshToken}
			/>
		{:else if pane === "error"}
			<PaneMessage tone="fault" cause={diff.error}>
				Could not load diff
				{#snippet actions()}
					<Button data-testid="diff-retry" onclick={() => diff.retry()}
						>Retry</Button
					>
				{/snippet}
			</PaneMessage>
		{:else if pane === "loading"}
			<PaneMessage tone="busy">Loading diff…</PaneMessage>
		{:else if pane === "no-changes"}
			<NoChanges
				{file}
				ignoreWhitespace={preferences.ignoreWhitespace.value}
				onshowwhitespace={() => preferences.ignoreWhitespace.choose(false)}
				path={shown.path}
				{threads}
				{repoPath}
			/>
		{:else if pane === "hunk" && drawn}
			<HunkView
				{activeMatch}
				bind:this={hunkView}
				{startAt}
				file={drawn}
				diffKind={shown.kind}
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
				diffKind={shown.kind}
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
				diffKind={shown.kind}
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
