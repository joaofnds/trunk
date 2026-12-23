<script lang="ts">
import MessageSquare from "@lucide/svelte/icons/message-square";
import { copySha } from "../../lib/clipboard.js";
import type { DiffStat, GraphCommit } from "../../lib/command-replies.js";
import { exactDate } from "../../lib/exact-date.js";
import type { ColumnVisibility } from "../../lib/graph/column-visibility.js";
import { MESSAGE_FLOOR } from "../../lib/graph/column-widths.js";
import {
	COLUMN_PADDING_X,
	TABLE_INSET_X,
} from "../../lib/graph/graph-constants.js";
import { isWipRow } from "../../lib/graph/wip-row.js";
import { currentMinute } from "../../lib/now.svelte.js";
import { relativeLabel } from "../../lib/relative-time.js";
import type { SelectModifiers } from "../../lib/repo/compare-select.js";
import { tallyTotal } from "../../lib/review/review-filter.js";
import { cutTooltip, tooltip } from "../../lib/tooltip.js";
import type { ReviewTally, WipStats } from "../../lib/types.js";
import LinkButton from "../../lib/ui/LinkButton.svelte";
import Avatar from "../Avatar.svelte";
import CommentBadge from "../review/CommentBadge.svelte";
import ConventionalSummary from "./ConventionalSummary.svelte";
import DiffSize from "./DiffSize.svelte";
import UncommittedSummary from "./UncommittedSummary.svelte";

interface Props {
	commit: GraphCommit;
	onselect?: (oid: string, mods?: SelectModifiers) => void;
	oncontextmenu?: (e: MouseEvent, commit: GraphCommit) => void;
	onenter?: () => void;
	onleave?: () => void;
	onfocus?: () => void;
	columnVisibility: ColumnVisibility;
	selected?: boolean;
	/** True when this row's OID is in the search results */
	isSearchMatch?: boolean;
	/** True when this row is the current navigated match */
	isCurrentMatch?: boolean;
	/** True when any search is active (for dimming non-matches) */
	isSearchActive?: boolean;
	/** True when this commit is in the active review session */
	inSession?: boolean;
	/** True when this commit is the transient range-base highlight */
	isPendingBase?: boolean;
	/** Review-comment count anchored to this commit (line comments + notes).
	 *  Parent zeroes it to enforce the toggle/active gate; badge self-hides at 0. */
	commentTally?: ReviewTally | null;
	/** The commit draft's subject, which the WIP row shows. Only set when isWip. */
	wipMessage?: string;
	/** File-status breakdown for the synthetic WIP row (only set when isWip). */
	wipStats?: WipStats;
	/** The WIP row's message labels the commit draft's Summary field: a click on
	 *  it asks for that field in place of selecting the row. Only set when isWip. */
	onfocusdraftsummary?: () => void;
	/** True while the commit draft's Summary field has the focus. */
	draftSummaryFocused?: boolean;
	/** Diff size for the Diff column. `undefined` = not yet computed (placeholder);
	 *  a present value with zeros = a real empty/binary commit. */
	diffStat?: DiffStat;
	/** How far the Message pan has moved the summary's text left, in px. */
	messageScrollX?: number;
}

let {
	commit,
	onselect,
	oncontextmenu,
	onenter,
	onleave,
	onfocus,
	columnVisibility,
	selected = false,
	isSearchMatch = false,
	isCurrentMatch = false,
	isSearchActive = false,
	inSession = false,
	isPendingBase = false,
	commentTally = null,
	wipMessage = "",
	wipStats,
	onfocusdraftsummary,
	draftSummaryFocused = false,
	diffStat,
	messageScrollX = 0,
}: Props = $props();

const dateLabel = $derived(
	relativeLabel(commit.author_timestamp, currentMinute()),
);

const isWip = $derived(isWipRow(commit));
const isStash = $derived(commit.is_stash);

/** No selection or search match fills the row, so a review tint or the hover may. */
const unfilled = $derived(!selected && !isSearchMatch && !isCurrentMatch);
</script>

<!-- Sized cells read their widths from the properties CommitGraph declares on the list
     root; mounted outside it, every sized cell collapses to its content. -->
<div
	data-testid="commit-row"
	role="option"
	aria-selected={selected}
	tabindex="-1"
	class="group relative flex h-row items-center cursor-pointer text-body text-text"
	class:hover:bg-hover={unfilled}
	class:bg-search-current={isCurrentMatch}
	class:bg-search-match={isSearchMatch && !isCurrentMatch}
	class:bg-selected-row={selected && !isSearchMatch && !isCurrentMatch}
	class:bg-warning-bg={unfilled && isPendingBase}
	class:bg-review-session={unfilled && inSession && !isPendingBase}
	class:ring-1={isPendingBase}
	class:ring-inset={isPendingBase}
	class:ring-warning={isPendingBase}
	class:search-dim={isSearchActive && unfilled}
	style:padding-inline="{TABLE_INSET_X}px"
	onclick={(e) =>
		onselect?.(commit.oid, {
			compare: e.metaKey || e.ctrlKey,
			range: e.shiftKey,
		})}
	onkeydown={(e) => {
		if (e.key === "Enter" || e.key === " ") {
			e.preventDefault();
			onselect?.(commit.oid);
		}
	}}
	oncontextmenu={(e: MouseEvent) => {
		if (oncontextmenu && !isWip) {
			e.preventDefault();
			oncontextmenu(e, commit);
		}
	}}
	onmouseenter={() => onenter?.()}
	onmouseleave={() => onleave?.()}
	onfocus={() => onfocus?.()}
>
	<!-- Column 1: Branch/Tag refs spacer (SVG overlay handles rendering) -->
	{#if columnVisibility.ref}
		<div
			data-column="ref"
			class="flex-shrink-0"
			style:padding="0 {COLUMN_PADDING_X}px"
		></div>
	{/if}

	<!-- Column 2: Graph -->
	{#if columnVisibility.graph}
		<div
			data-column="graph"
			class="relative z-1 flex items-center flex-shrink-0 overflow-hidden"
			style:padding="0 {COLUMN_PADDING_X}px"
		> </div>
	{/if}

	<!-- Column 3: Message (flex-1, always visible) + WIP file badges + trailing comment badge -->
	<div
		data-column="message"
		class="flex-1 self-stretch flex items-center gap-2 overflow-hidden"
		style:padding="0 {COLUMN_PADDING_X}px"
		style:min-width="{MESSAGE_FLOOR}px"
	>
		{#if isWip}
			<UncommittedSummary
				summary={wipMessage}
				stats={wipStats}
				draftFocused={draftSummaryFocused}
				onedit={onfocusdraftsummary}
				{onfocus}
			/>
		{:else if isStash}
			<span
				data-testid="commit-row-summary"
				data-message-summary
				class="flex-1 overflow-hidden text-ellipsis whitespace-nowrap italic text-text-muted"
				use:cutTooltip={commit.summary}
				><span style:margin-left="{-messageScrollX}px"
					>{commit.summary}</span
				></span
			>
		{:else}
			<span
				data-testid="commit-row-summary"
				data-message-summary
				class="flex-1 overflow-hidden text-ellipsis whitespace-nowrap"
				use:cutTooltip={commit.summary}
				><span style:margin-left="{-messageScrollX}px"
					><ConventionalSummary summary={commit.summary} /></span
				></span
			>
		{/if}
		{#if inSession && tallyTotal(commentTally) === 0}
			<span
				class="shrink-0 text-text-muted"
				role="img"
				aria-label="In current review"
				use:tooltip={"In current review"}
			>
				<MessageSquare size={12} aria-hidden="true" />
			</span>
		{:else}
			<CommentBadge tally={commentTally} />
		{/if}
	</div>

	{#if columnVisibility.diff}
		<DiffSize stat={diffStat} />
	{/if}

	<!-- Column 5: Author -->
	{#if columnVisibility.author}
		<div
			data-column="author"
			class="flex-shrink-0 flex items-center text-callout text-text-muted"
			style:padding="0 {COLUMN_PADDING_X}px"
		>
			{#if !isWip && !isStash}
				<span
					data-testid="commit-author"
					class="flex items-center gap-2 min-w-0 w-full"
					use:cutTooltip={commit.author_name}
					><Avatar name={commit.author_name} />
					<span
						data-author-name
						class="overflow-hidden text-ellipsis whitespace-nowrap"
						>{commit.author_name}</span
					></span
				>
			{/if}
		</div>
	{/if}

	<!-- Column 6: Date -->
	{#if columnVisibility.date}
		<div
			data-column="date"
			class="flex-shrink-0 overflow-hidden whitespace-nowrap text-small text-text-muted"
			style:padding="0 {COLUMN_PADDING_X}px"
		>
			{#if !isWip && !isStash}
				<span data-testid="commit-date" use:exactDate={commit.author_timestamp}
					>{dateLabel}</span
				>
			{/if}
		</div>
	{/if}

	<!-- Column 7: SHA — click to copy the full oid (stops row select on click + keydown) -->
	{#if columnVisibility.sha}
		<div
			data-column="sha"
			class="flex-shrink-0 overflow-hidden whitespace-nowrap text-small"
			style:padding="0 {COLUMN_PADDING_X}px"
		>
			{#if !isWip && !isStash}
				<LinkButton
					mono
					truncate
					tone="muted"
					title="Copy SHA"
					onclick={(e) => {
						e.stopPropagation();
						copySha(commit.oid);
					}}
					onkeydown={(e) => e.stopPropagation()}
					>{commit.short_oid}</LinkButton
				>
			{/if}
		</div>
	{/if}
</div>

<style>
/* A row the open search did not match steps back so the matches read first. */
.search-dim {
	opacity: var(--opacity-search-dim);
}
</style>
