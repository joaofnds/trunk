<script lang="ts" module>
/** The toolbar's way into the history of the file shown, where the history
 *  open lists another. */
export interface FollowFile {
	/** Names the file and the commit the history would start from. */
	readonly title: string;
	readonly onfollow: () => void;
}
</script>

<script lang="ts">
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import ChevronLeft from "@lucide/svelte/icons/chevron-left";
import ChevronUp from "@lucide/svelte/icons/chevron-up";
import Code2 from "@lucide/svelte/icons/code-2";
import Columns2 from "@lucide/svelte/icons/columns-2";
import Eye from "@lucide/svelte/icons/eye";
import FoldVertical from "@lucide/svelte/icons/fold-vertical";
import History from "@lucide/svelte/icons/history";
import Rows2 from "@lucide/svelte/icons/rows-2";
import SlidersHorizontal from "@lucide/svelte/icons/sliders-horizontal";
import Space from "@lucide/svelte/icons/space";
import UnfoldVertical from "@lucide/svelte/icons/unfold-vertical";
import UserRound from "@lucide/svelte/icons/user-round";
import UsersRound from "@lucide/svelte/icons/users-round";
import X from "@lucide/svelte/icons/x";
import { onMount, type Snippet } from "svelte";
import { fromAction } from "svelte/attachments";
import type { BlameFailure } from "../../lib/blame-column.svelte.js";
import { retryOffer } from "../../lib/blame-options.js";
import type { LineSide } from "../../lib/blame-target.js";
import type { PanelDiffKind } from "../../lib/comment-matching.js";
import type { DiffNav } from "../../lib/diff-nav.js";
import { fileStatusOf } from "../../lib/file-status.js";
import { isMarkdownPath } from "../../lib/markdown.js";
import { DIFF_ROW_FONT, measureRowMetrics } from "../../lib/row-metrics.js";
import { singleClick } from "../../lib/single-click.js";
import {
	STATUS_BADGES,
	UNKNOWN_STATUS_BADGE,
} from "../../lib/status-badges.js";
import { tooltip } from "../../lib/tooltip.js";
import type {
	ContentMode,
	DiffStatus,
	LayoutMode,
	RenderMode,
	ReviewTally,
} from "../../lib/types.js";
import Button from "../../lib/ui/Button.svelte";
import ButtonGroup from "../../lib/ui/ButtonGroup.svelte";
import LinkButton from "../../lib/ui/LinkButton.svelte";
import CommentBadge from "../CommentBadge.svelte";
import FilePathLabel from "../FilePathLabel.svelte";
import DiffActionButton from "./DiffActionButton.svelte";
import DiffActionGroup from "./DiffActionGroup.svelte";
import DiffTextControls from "./DiffTextControls.svelte";

interface Props {
	navigation?: Pick<DiffNav, "position" | "step"> | null;
	contentMode: ContentMode;
	layoutMode: LayoutMode;
	renderMode: RenderMode;
	oncontentmodechange: (mode: ContentMode) => void;
	onlayoutmodechange: (mode: LayoutMode) => void;
	onrendermodechange: (mode: RenderMode) => void;
	selectedPath: string | null;
	selectedStatus?: DiffStatus | null;
	selectedOldPath?: string | null;
	diffKind: PanelDiffKind;
	hunkOperationInFlight: boolean;
	ignoreWhitespace: boolean;
	showInvisibles: boolean;
	wordWrap: boolean;
	takesComments: boolean;
	byteEscapedPath?: boolean;
	/** The selected file's threads the badge counts, by state. */
	commentTally?: ReviewTally | null;
	onignorewhitespacechange: (value: boolean) => void;
	onshowinvisibleschange: (value: boolean) => void;
	onwordwrapchange: (value: boolean) => void;
	/** Whether a click on a line of code shows who last changed it. */
	lineCredit: boolean;
	/** Whether this diff names who changed its lines at all. */
	offersLineCredit: boolean;
	onlinecreditchange: (shown: boolean) => void;
	/** Whether this diff can show who last changed each line beside its numbers. */
	offersBlame?: boolean;
	/** Whether the blame column shows. */
	blameOpen?: boolean;
	/** Whether the column is reading who changed the lines. */
	blameBusy?: boolean;
	/** Why the column could not read who changed the lines, if it could not. */
	blameFailure?: BlameFailure | null;
	onblamechange?: (open: boolean) => void;
	onblameretry?: () => void;
	/** Offers the blame options in a menu below `anchor`, the button's box. */
	onblameoptions?: (anchor: DOMRect) => void;
	/** The half the blame column credits in split layout. */
	blameHalf?: LineSide;
	onblamehalfchange?: (half: LineSide) => void;
	/** The credit of the reader's line, while its row has no room for it. */
	credit?: Snippet | null;
	onstagefile: () => void;
	onunstagefile: () => void;
	ondiscardfile: () => void;
	oncommentfile: () => void;
	onclose: () => void;
	/** Opens the file's history from the revision shown back, through its
	 *  renames, or closes it while it is open. Without it the toolbar offers no
	 *  history. */
	onfilehistory?: () => void;
	/** Whether the history open is this file's. */
	fileHistoryOpen?: boolean;
	/** Lists the history of the file shown in place of the one listed, named
	 *  by `title`. The toolbar offers it in place of the history toggle. */
	followFile?: FollowFile | null;
	/** Names the view the diff covers, where closing it returns to. */
	backLabel?: string | null;
	showsLines?: boolean;
}

let {
	navigation = null,
	contentMode,
	layoutMode,
	renderMode,
	oncontentmodechange,
	onlayoutmodechange,
	onrendermodechange,
	selectedPath,
	selectedStatus = null,
	selectedOldPath = null,
	diffKind,
	hunkOperationInFlight,
	ignoreWhitespace,
	showInvisibles,
	wordWrap,
	takesComments,
	byteEscapedPath = false,
	commentTally = null,
	onignorewhitespacechange,
	onshowinvisibleschange,
	onwordwrapchange,
	lineCredit,
	offersLineCredit,
	onlinecreditchange,
	offersBlame = false,
	blameOpen = false,
	blameBusy = false,
	blameFailure = null,
	onblamechange = () => {},
	onblameretry = () => {},
	onblameoptions = () => {},
	blameHalf = "new",
	onblamehalfchange = () => {},
	credit = null,
	onstagefile,
	onunstagefile,
	ondiscardfile,
	oncommentfile,
	onclose,
	onfilehistory,
	fileHistoryOpen = false,
	followFile = null,
	backLabel = null,
	showsLines = true,
}: Props = $props();

// Rendered prose collapses whitespace by nature, so the invisibles toggle
// cannot mean anything while the preview is the active view (renderMode only
// takes effect for markdown files — DiffViewer's routing gate).
// Wrapped-row heights are derived from a column count, which only describes the
// layout when every glyph advances the same width. A toggle that reads as on
// while its effect is off is a lie the UI tells, so the toggle goes away
// instead (P-8).
let fontProbe = $state<HTMLSpanElement | null>(null);
let fixedPitch = $state(true);

onMount(() => {
	if (fontProbe) fixedPitch = measureRowMetrics(fontProbe).monospace;
});

const badge = $derived(
	selectedStatus === null
		? null
		: (STATUS_BADGES[fileStatusOf(selectedStatus)] ?? UNKNOWN_STATUS_BADGE),
);

const stagingBlocked = $derived(
	ignoreWhitespace && showsLines
		? "Staging is disabled while whitespace changes are ignored"
		: undefined,
);
const commentsOnFile = $derived(takesComments && diffKind !== "current_file");
const hasFileActions = $derived(
	commentsOnFile || diffKind === "unstaged" || diffKind === "staged",
);
const markdownFile = $derived(
	selectedPath !== null && isMarkdownPath(selectedPath),
);

const commentCount = $derived(
	Object.values(commentTally ?? {}).reduce((sum, n) => sum + n, 0),
);

const renderedActive = $derived(renderMode === "rendered" && markdownFile);

// Keep the back label until the observer reports a narrow pane.
let toolbarWidth = $state(Number.POSITIVE_INFINITY);

function observeToolbarWidth(toolbar: HTMLElement) {
	const observer = new ResizeObserver((entries) => {
		for (const entry of entries) toolbarWidth = entry.contentRect.width;
	});
	observer.observe(toolbar);
	return () => observer.disconnect();
}

const compactBack = $derived(toolbarWidth < 488);
const position = $derived(navigation?.position());
const minimumStops = $derived(contentMode === "hunk" ? 2 : 1);
const unit = $derived(contentMode === "hunk" ? "hunk" : "change");
</script>

<div class="toolbar-container">
	<div
		class="toolbar"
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
				{#if selectedPath !== null}
					<span
						class="flex min-w-0"
						data-testid="diff-path"
						data-path={selectedPath}
					>
						<FilePathLabel path={selectedPath} oldPath={selectedOldPath} />
					</span>
				{/if}
				<CommentBadge count={commentCount} tally={commentTally} />
			</span>
			{#if credit}
				<span class="line-credit">{@render credit()}</span>
			{/if}
			{#if position && position.total >= minimumStops}
				<fieldset
					class="pager inline-flex shrink-0 items-center"
					aria-label="Diff navigation"
				>
					<Button
						icon
						size="sm"
						variant="ghost"
						aria-label="Previous {unit}"
						aria-keyshortcuts="["
						tooltip="Previous {unit}  ["
						aria-disabled={position.previous < 0}
						onclick={() => navigation?.step(-1)}
					>
						<ChevronUp size={14} aria-hidden="true" />
					</Button>
					<span
						role="status"
						aria-label={contentMode === "hunk" ? "Hunk" : "Change"}
						class="pager-position text-caption text-text-muted tabular-nums"
						><span>{position.current}</span> /
						<span>{position.total}</span></span
					>
					<Button
						icon
						size="sm"
						variant="ghost"
						aria-label="Next {unit}"
						aria-keyshortcuts="]"
						tooltip="Next {unit}  ]"
						aria-disabled={position.next < 0}
						onclick={() => navigation?.step(1)}
					>
						<ChevronDown size={14} aria-hidden="true" />
					</Button>
				</fieldset>
			{/if}
		</div>
		{#if markdownFile || showsLines}
			<fieldset class="view-controls" aria-label="Diff view controls">
				{#if markdownFile}
					<Button
						icon
						size="sm"
						variant="ghost"
						disabled={byteEscapedPath}
						title={byteEscapedPath
							? "Markdown previews require a UTF-8 file path"
							: renderMode === "source"
								? "Show rendered markdown"
								: "Show source"}
						onclick={() =>
							onrendermodechange(
								renderMode === "source" ? "rendered" : "source",
							)}
					>
						{#if renderMode === "source"}
							<Eye size={14} />
						{:else}
							<Code2 size={14} />
						{/if}
					</Button>
				{/if}

				{#if showsLines}
					{#if diffKind !== "current_file"}
						<Button
							icon
							size="sm"
							variant="ghost"
							title={contentMode === "hunk" ? "Show full file" : "Show hunks"}
							onclick={() =>
								oncontentmodechange(contentMode === "hunk" ? "full" : "hunk")}
						>
							{#if contentMode === "hunk"}
								<UnfoldVertical size={14} />
							{:else}
								<FoldVertical size={14} />
							{/if}
						</Button>
					{/if}

					<Button
						icon
						size="sm"
						variant="ghost"
						title={layoutMode === "inline"
							? "Side-by-side view"
							: "Inline view"}
						onclick={() =>
							onlayoutmodechange(layoutMode === "inline" ? "split" : "inline")}
					>
						{#if layoutMode === "inline"}
							<Columns2 size={14} />
						{:else}
							<Rows2 size={14} />
						{/if}
					</Button>

					<Button
						icon
						size="sm"
						variant="ghost"
						aria-pressed={ignoreWhitespace}
						title="Ignore whitespace changes"
						onclick={() => onignorewhitespacechange(!ignoreWhitespace)}
					>
						<Space size={14} />
					</Button>
					<DiffTextControls
						{showInvisibles}
						{wordWrap}
						{fixedPitch}
						{renderedActive}
						{onshowinvisibleschange}
						{onwordwrapchange}
					/>
					{#if offersLineCredit}
						<Button
							icon
							size="sm"
							variant="ghost"
							aria-label="Show who changed the line you're on"
							aria-pressed={lineCredit}
							tooltip="Show who changed the line you're on"
							onclick={() => onlinecreditchange(!lineCredit)}
						>
							<UserRound size={14} aria-hidden="true" />
						</Button>
					{/if}
					{#if offersBlame}
						<Button
							icon
							size="sm"
							variant="ghost"
							aria-label="Show who last changed each line"
							aria-pressed={blameOpen}
							busy={blameBusy}
							tooltip="Show who last changed each line"
							onclick={() => onblamechange(!blameOpen)}
						>
							<UsersRound size={14} aria-hidden="true" />
						</Button>
						{#if blameOpen}
							<Button
								icon
								size="sm"
								variant="ghost"
								aria-label="Blame options"
								tooltip="Blame options"
								onclick={(event) =>
									onblameoptions(event.currentTarget.getBoundingClientRect())}
							>
								<SlidersHorizontal size={14} aria-hidden="true" />
							</Button>
						{/if}
						{#if blameFailure}
							{@const failure = blameFailure}
							{@const offer = retryOffer(failure.listRefused)}
							<LinkButton
								tone="muted"
								aria-label="Could not read who last changed these lines: {failure.message}. {offer.action}."
								onclick={onblameretry}
								{@attach fromAction(
									tooltip,
									() => `${failure.message}\n${offer.hint}`,
								)}
								>{failure.listRefused
									? "Ignore list unreadable"
									: "Authors unknown"}</LinkButton
							>
						{/if}
						{#if blameOpen && layoutMode === "split"}
							<ButtonGroup size="sm">
								<Button
									joined
									size="sm"
									aria-pressed={blameHalf === "old"}
									tooltip="Blame the lines before the change"
									onclick={() => onblamehalfchange("old")}
									>Before</Button
								>
								<Button
									joined
									size="sm"
									aria-pressed={blameHalf === "new"}
									tooltip="Blame the lines after the change"
									onclick={() => onblamehalfchange("new")}
									>After</Button
								>
							</ButtonGroup>
						{/if}
					{/if}
				{/if}
				{#if followFile}
					<Button
						size="sm"
						variant="ghost"
						tooltip={followFile.title}
						onclick={followFile.onfollow}
					>
						<History size={14} aria-hidden="true" />
						Follow file
					</Button>
				{:else if onfilehistory}
					<Button
						icon
						size="sm"
						variant="ghost"
						aria-label="File history"
						aria-pressed={fileHistoryOpen}
						tooltip="File history"
						onclick={onfilehistory}
					>
						<History size={14} aria-hidden="true" />
					</Button>
				{/if}
			</fieldset>
		{/if}
		{#if hasFileActions}
			<div class="file-actions">
				<DiffActionGroup label="File" header>
					{#if commentsOnFile}
						<DiffActionButton
							action="comment"
							label="Comment File"
							disabled={byteEscapedPath}
							disabledReason={byteEscapedPath
								? "Comments require a UTF-8 file path"
								: undefined}
							onclick={oncommentfile}
						/>
					{/if}
					{#if diffKind === "unstaged"}
						<DiffActionButton
							action="discard"
							label="Discard File"
							disabled={hunkOperationInFlight}
							onclick={ondiscardfile}
						/>
						<DiffActionButton
							action="stage"
							label="Stage File"
							disabled={hunkOperationInFlight || stagingBlocked !== undefined}
							disabledReason={stagingBlocked}
							onclick={(event) => singleClick(event, onstagefile)}
						/>
					{:else if diffKind === "staged"}
						<DiffActionButton
							action="unstage"
							label="Unstage File"
							disabled={hunkOperationInFlight || stagingBlocked !== undefined}
							disabledReason={stagingBlocked}
							onclick={(event) => singleClick(event, onunstagefile)}
						/>
					{/if}
				</DiffActionGroup>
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
		<span
			class="font-probe"
			bind:this={fontProbe}
			style:font-family={DIFF_ROW_FONT.fontFamily}
			style:font-size={DIFF_ROW_FONT.fontSize}
			style:line-height={DIFF_ROW_FONT.lineHeight}
		></span>
	</div>
</div>

<style>
.font-probe {
	position: absolute;
	visibility: hidden;
	pointer-events: none;
}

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

.pager-position {
	display: grid;
	grid-template-columns: 1fr auto 1fr;
	column-gap: var(--space-1);
	text-align: end;
}

.view-controls {
	grid-area: view;
	display: flex;
	align-items: center;
	gap: var(--space-1);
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
	.view-controls {
		flex-wrap: wrap;
	}
	.view-controls:has(+ .file-actions) {
		padding-inline-end: 0;
		border-inline-end: 0;
	}
}

@container diff-toolbar (min-width: 272px) and (max-width: 552px) {
	.toolbar:has(.pager) {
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
	.toolbar:has(.pager) {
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

/* The reader's line and who last changed it, beside the path, which keeps at
   least half the room. */
.line-credit {
	display: flex;
	align-items: baseline;
	gap: var(--space-1);
	flex: 0 1 auto;
	min-width: 0;
	max-width: 50%;
	font-size: var(--text-small);
	white-space: nowrap;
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
