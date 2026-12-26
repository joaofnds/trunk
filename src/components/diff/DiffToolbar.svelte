<script lang="ts">
import ChevronLeft from "@lucide/svelte/icons/chevron-left";
import X from "@lucide/svelte/icons/x";
import type { BlameControls } from "../../lib/diff/diff-authors.svelte.js";
import type { DiffNav } from "../../lib/diff/diff-nav.js";
import type { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import type { ShownDiff } from "../../lib/diff/shown-diff.svelte.js";
import type { DiffModes } from "../../lib/diff/view-modes.svelte.js";
import type { FileHistoryToggle } from "../../lib/history/file-history-toggle.js";
import { isMarkdownPath } from "../../lib/markdown.js";
import type { ReviewTally } from "../../lib/review/review-filter.js";
import type { StagingAction } from "../../lib/staging/working-tree-file.js";
import Button from "../../lib/ui/Button.svelte";
import CommentBadge from "../CommentBadge.svelte";
import FilePathLabel from "../files/FilePathLabel.svelte";
import StatusLetter from "../files/StatusLetter.svelte";
import DiffFileActions from "./DiffFileActions.svelte";
import DiffPager from "./DiffPager.svelte";
import DiffViewControls from "./DiffViewControls.svelte";

interface Props {
	navigation: Pick<DiffNav, "position" | "step"> | null;
	shown: Pick<
		ShownDiff,
		"kind" | "path" | "file" | "named" | "status" | "byteEscaped"
	>;
	preferences: DiffPreferences;
	modes: DiffModes;
	authors: BlameControls;
	fileHistory: FileHistoryToggle | null;
	takesComments: boolean;
	commentTally: ReviewTally | null;
	staging: boolean;
	onstaging: (action: StagingAction) => void;
	oncommentfile: () => void;
	onclose: () => void;
	backLabel: string | null;
}

const {
	navigation,
	shown,
	preferences,
	modes,
	authors,
	fileHistory,
	takesComments,
	commentTally,
	staging,
	onstaging,
	oncommentfile,
	onclose,
	backLabel,
}: Props = $props();

const markdown = $derived(shown.path !== null && isMarkdownPath(shown.path));
const showsLines = $derived(!shown.file?.is_binary);

const commentsOnFile = $derived(
	takesComments && shown.path !== null && shown.kind !== "current_file",
);
const hasFileActions = $derived(
	commentsOnFile || shown.kind === "unstaged" || shown.kind === "staged",
);

const position = $derived(navigation?.position() ?? null);
/** One hunk is already on screen, while the file shown whole can hold its only
 *  change out of sight. */
const paged = $derived(
	position !== null && position.total >= (modes.content === "hunk" ? 2 : 1),
);

let toolbarWidth = $state(Number.POSITIVE_INFINITY);
const compactBack = $derived(toolbarWidth < 488);

function observeToolbarWidth(toolbar: HTMLElement) {
	const observer = new ResizeObserver((entries) => {
		for (const entry of entries) toolbarWidth = entry.contentRect.width;
	});
	observer.observe(toolbar);
	return () => observer.disconnect();
}
</script>

<div data-testid="diff-toolbar" class="toolbar-container">
	<div
		class={["toolbar", paged && "paged"]}
		{@attach backLabel === null ? undefined : observeToolbarWidth}
	>
		<div class="file-identity" data-testid="diff-identity">
			{#if backLabel !== null}
				<Button
					icon={compactBack}
					size="sm"
					variant="ghost"
					aria-label={backLabel}
					tooltip={compactBack ? backLabel : undefined}
					onclick={onclose}
				>
					{#if compactBack}
						<ChevronLeft size={14} aria-hidden="true" />
					{:else}
						<ChevronLeft size={12} aria-hidden="true" />
						{backLabel}
					{/if}
				</Button>
			{/if}
			{#if shown.status !== null}
				<StatusLetter status={shown.status} />
			{/if}

			<span
				class="flex flex-1 items-baseline gap-1 overflow-hidden text-left text-small text-text"
			>
				{#if shown.path !== null}
					<span
						class="flex min-w-0"
						data-testid="diff-path"
						data-path={shown.path}
					>
						<FilePathLabel
							path={shown.path}
							oldPath={shown.named?.old_path ?? null}
						/>
					</span>
				{/if}
				<CommentBadge tally={commentTally} />
			</span>
			{#if navigation && position && paged}
				<DiffPager
					{position}
					contentMode={modes.content}
					onstep={(direction) => navigation.step(direction)}
				/>
			{/if}
		</div>
		{#if markdown || showsLines}
			<div class="view-controls">
				<DiffViewControls
					{shown}
					{markdown}
					{showsLines}
					{preferences}
					{modes}
					{authors}
					{fileHistory}
				/>
			</div>
		{/if}
		{#if hasFileActions}
			<div class="file-actions">
				<DiffFileActions
					{shown}
					takesComments={commentsOnFile}
					ignoreWhitespace={preferences.ignoreWhitespace.value}
					{staging}
					{onstaging}
					oncomment={oncommentfile}
				/>
			</div>
		{/if}

		<div class="close">
			<Button
				icon
				size="sm"
				variant="ghost"
				aria-label="Close diff"
				tooltip="Close diff"
				onclick={onclose}
			>
				<X size={14} />
			</Button>
		</div>
	</div>
</div>

<style>
.toolbar-container {
	container: diff-toolbar / inline-size;
	flex-shrink: 0;
}

.toolbar {
	display: grid;
	grid-template-columns: minmax(0, 1fr) repeat(3, auto);
	grid-template-areas: "identity view actions close";
	grid-auto-rows: minmax(var(--bar-h), auto);
	align-items: center;
	column-gap: var(--space-2);
	padding-inline: var(--space-2);
	box-shadow: var(--shadow-hairline);
}

.file-identity {
	grid-area: identity;
	display: flex;
	align-items: center;
	gap: var(--space-1);
	min-width: 0;
}

.view-controls {
	grid-area: view;
	min-inline-size: 0;
}

.view-controls:has(+ .file-actions) {
	padding-inline-end: var(--space-2);
	border-inline-end: 1px solid var(--color-border);
}

.file-actions {
	grid-area: actions;
	justify-self: end;
	display: flex;
	align-items: center;
}

.close {
	grid-area: close;
	justify-self: end;
}

@container diff-toolbar (min-width: 272px) and (max-width: 440px) {
	.toolbar:has(.view-controls) {
		grid-template-columns: minmax(0, 1fr) auto;
		grid-template-areas:
			"identity close"
			"view actions";
	}
	.view-controls:has(+ .file-actions) {
		padding-inline-end: 0;
		border-inline-end: 0;
	}
}

@container diff-toolbar (min-width: 272px) and (max-width: 552px) {
	.toolbar.paged {
		grid-template-columns: minmax(0, 1fr) auto var(--control-sm-h);
		grid-template-areas:
			"identity identity close"
			"view actions actions";
	}
}

@container diff-toolbar (max-width: 272px) {
	.toolbar {
		overflow-x: auto;
		scrollbar-width: thin;
	}
	.toolbar.paged {
		grid-template-columns: minmax(16em, 1fr) repeat(3, auto);
		grid-template-areas: "identity view actions close";
	}
}
</style>
