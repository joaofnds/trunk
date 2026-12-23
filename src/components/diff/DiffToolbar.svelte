<script lang="ts">
import ChevronLeft from "@lucide/svelte/icons/chevron-left";
import X from "@lucide/svelte/icons/x";
import type { DiffNav } from "../../lib/diff/diff-nav.js";
import type { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import type { ViewToggle } from "../../lib/diff/diff-view-menu.js";
import { fileStatusOf } from "../../lib/files/file-status.js";
import {
	STATUS_BADGES,
	UNKNOWN_STATUS_BADGE,
} from "../../lib/files/status-badges.js";
import type { BlameColumn } from "../../lib/history/blame-column.svelte.js";
import type { FileHistoryToggle } from "../../lib/history/file-history-toggle.js";
import { isMarkdownPath } from "../../lib/markdown.js";
import type { ShownDiff } from "../../lib/repo/shown-diff.svelte.js";
import type { StagingAction } from "../../lib/repo/working-tree-file.js";
import type { PanelDiffKind } from "../../lib/review/comment-matching.js";
import type {
	ContentMode,
	LayoutMode,
	RenderMode,
	ReviewTally,
} from "../../lib/types.js";
import Button from "../../lib/ui/Button.svelte";
import FilePathLabel from "../files/FilePathLabel.svelte";
import CommentBadge from "../review/CommentBadge.svelte";
import DiffFileActions from "./DiffFileActions.svelte";
import DiffPager from "./DiffPager.svelte";
import DiffViewControls from "./DiffViewControls.svelte";

interface Props {
	navigation?: Pick<DiffNav, "position" | "step"> | null;
	shown: Pick<ShownDiff, "path" | "file" | "status" | "byteEscaped">;
	diffKind: PanelDiffKind;
	preferences: DiffPreferences;
	contentMode: ContentMode;
	renderMode: RenderMode;
	oncontentmodechange: (mode: ContentMode) => void;
	onlayoutmodechange: (mode: LayoutMode) => void;
	onrendermodechange: (mode: RenderMode) => void;
	takesComments: boolean;
	/** The selected file's threads the badge counts, by state. */
	commentTally?: ReviewTally | null;
	/** Who last changed each line, or null where the diff cannot show it. */
	blame?: Pick<BlameColumn, "file" | "status"> | null;
	onblameretry?: () => void;
	fileHistory?: FileHistoryToggle | null;
	/** Offers `toggles` and the blame options in the More menu below
	 *  `anchor`, the button's box. */
	onmore?: (anchor: DOMRect, toggles: ViewToggle[]) => void;
	/** Whether a staging action is under way. */
	staging: boolean;
	onstaging: (action: StagingAction) => void;
	oncommentfile: () => void;
	onclose: () => void;
	/** Names the view the diff covers, where closing it returns to. */
	backLabel?: string | null;
}

let {
	navigation = null,
	shown,
	diffKind,
	preferences,
	contentMode,
	renderMode,
	oncontentmodechange,
	onlayoutmodechange,
	onrendermodechange,
	takesComments,
	commentTally = null,
	blame = null,
	onblameretry = () => {},
	fileHistory = null,
	onmore = () => {},
	staging,
	onstaging,
	oncommentfile,
	onclose,
	backLabel = null,
}: Props = $props();

const badge = $derived(
	shown.status === null
		? null
		: (STATUS_BADGES[fileStatusOf(shown.status)] ?? UNKNOWN_STATUS_BADGE),
);
const markdown = $derived(shown.path !== null && isMarkdownPath(shown.path));
const showsLines = $derived(!shown.file?.is_binary);

const commentsOnFile = $derived(
	takesComments && shown.path !== null && diffKind !== "current_file",
);
const hasFileActions = $derived(
	commentsOnFile || diffKind === "unstaged" || diffKind === "staged",
);

const position = $derived(navigation?.position() ?? null);
/** One hunk is already on screen, while the file shown whole can hold its only
 *  change out of sight. */
const paged = $derived(
	position !== null && position.total >= (contentMode === "hunk" ? 2 : 1),
);

// Keep the back label until the observer reports a narrow pane.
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

<div class="toolbar-container">
	<div
		class={["toolbar", paged && "paged"]}
		{@attach backLabel !== null ? observeToolbarWidth : undefined}
	>
		<div class="file-identity">
			{#if backLabel !== null}
				<Button
					icon={compactBack}
					size="sm"
					variant="ghost"
					aria-label={backLabel}
					title={compactBack ? backLabel : undefined}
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
			{#if badge !== null}
				<span
					data-testid="diff-status-badge"
					class="status-badge"
					title={badge.title}
					style:color={badge.color}
					style:background="color-mix(in oklch, {badge.color} 6%, transparent)"
					>{badge.letter}</span
				>
			{/if}

			<span class="filename">
				{#if shown.path !== null}
					<span
						class="flex min-w-0"
						data-testid="diff-path"
						data-path={shown.path}
					>
						<FilePathLabel
							path={shown.path}
							oldPath={shown.file?.old_path ?? null}
						/>
					</span>
				{/if}
				<CommentBadge tally={commentTally} />
			</span>
			{#if navigation && position && paged}
				<DiffPager
					{position}
					{contentMode}
					onstep={(direction) => navigation.step(direction)}
				/>
			{/if}
		</div>
		{#if markdown || showsLines}
			<div class="view-controls">
				<DiffViewControls
					{shown}
					{diffKind}
					{markdown}
					{showsLines}
					{contentMode}
					{renderMode}
					{preferences}
					{oncontentmodechange}
					{onlayoutmodechange}
					{onrendermodechange}
					{blame}
					{onblameretry}
					{fileHistory}
					{onmore}
				/>
			</div>
		{/if}
		{#if hasFileActions}
			<div class="file-actions">
				<DiffFileActions
					{shown}
					{diffKind}
					takesComments={commentsOnFile}
					ignoreWhitespace={preferences.ignoreWhitespace}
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
	box-shadow: inset 0 -1px 0 var(--color-border);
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

/* Below two rows' usable width, scroll the controls instead of pushing the
   diff and its comment editor out of a short pane. */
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

.filename {
	flex: 1;
	overflow: hidden;
	display: flex;
	align-items: baseline;
	gap: var(--space-1);
	font-size: var(--text-small);
	color: var(--color-text);
	text-align: left;
}

.status-badge {
	flex-shrink: 0;
	display: inline-flex;
	align-items: center;
	justify-content: center;
	width: calc(4 * var(--u));
	height: calc(4 * var(--u));
	border-radius: var(--radius);
	font-family: var(--font-mono);
	font-weight: var(--weight-semibold);
	font-size: var(--text-caption);
	line-height: var(--leading-none);
}
</style>
