<script lang="ts">
import MessageSquare from "@lucide/svelte/icons/message-square";
import { copySha } from "../../lib/clipboard.js";
import type { DiffStat, GraphCommit } from "../../lib/command-replies.js";
import { exactDate } from "../../lib/exact-date.js";
import type { ColumnVisibility } from "../../lib/graph/column-visibility.js";
import { MESSAGE_FLOOR } from "../../lib/graph/column-widths.js";
import type { SelectModifiers } from "../../lib/graph/compare-select.js";
import {
	COLUMN_PADDING_X,
	TABLE_INSET_X,
} from "../../lib/graph/graph-constants.js";
import { isWipRow } from "../../lib/graph/wip-row.js";
import { getMinuteClock } from "../../lib/minute-clock.svelte.js";
import { relativeLabel } from "../../lib/relative-time.js";
import { tallyTotal } from "../../lib/review/review-filter.js";
import type { ReviewTally, WipStats } from "../../lib/types.js";
import LinkButton from "../../lib/ui/LinkButton.svelte";
import Avatar from "../Avatar.svelte";
import CommentBadge from "../CommentBadge.svelte";
import ConventionalSummary from "./ConventionalSummary.svelte";
import DiffSize from "./DiffSize.svelte";
import UncommittedSummary from "./UncommittedSummary.svelte";

interface Props {
	commit: GraphCommit;
	onselect: (oid: string, mods?: SelectModifiers) => void;
	oncontextmenu: (e: MouseEvent, commit: GraphCommit) => void;
	onenter: () => void;
	onleave: () => void;
	onfocus: () => void;
	columnVisibility: ColumnVisibility;
	selected: boolean;
	isSearchMatch: boolean;
	isCurrentMatch: boolean;
	isSearchActive: boolean;
	inSession: boolean;
	isPendingBase: boolean;
	commentTally: ReviewTally | null;
	wipMessage: string;
	wipStats: WipStats;
	onfocusdraftsummary: () => void;
	draftSummaryFocused: boolean;
	/** Undefined until it is counted. Zeros are a real empty or binary commit. */
	diffStat: DiffStat | undefined;
	messageScrollX: number;
}

let {
	commit,
	onselect,
	oncontextmenu,
	onenter,
	onleave,
	onfocus,
	columnVisibility,
	selected,
	isSearchMatch,
	isCurrentMatch,
	isSearchActive,
	inSession,
	isPendingBase,
	commentTally,
	wipMessage,
	wipStats,
	onfocusdraftsummary,
	draftSummaryFocused,
	diffStat,
	messageScrollX,
}: Props = $props();

const clock = getMinuteClock();

const dateLabel = $derived(
	relativeLabel(commit.author_timestamp, { nowMinute: clock.minute }),
);

const isWip = $derived(isWipRow(commit));
const isStash = $derived(commit.is_stash);

const unfilled = $derived(!selected && !isSearchMatch && !isCurrentMatch);
</script>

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
		onselect(commit.oid, {
			compare: e.metaKey || e.ctrlKey,
			range: e.shiftKey,
		})}
	onkeydown={(e) => {
		if (e.key === "Enter" || e.key === " ") {
			e.preventDefault();
			onselect(commit.oid);
		}
	}}
	oncontextmenu={(e: MouseEvent) => {
		if (!isWip) {
			e.preventDefault();
			oncontextmenu(e, commit);
		}
	}}
	onmouseenter={onenter}
	onmouseleave={onleave}
	{onfocus}
>
	{#if columnVisibility.ref}
		<div
			data-column="ref"
			class="flex-shrink-0"
			style:padding="0 {COLUMN_PADDING_X}px"
		></div>
	{/if}

	{#if columnVisibility.graph}
		<div
			data-column="graph"
			class="relative z-1 flex items-center flex-shrink-0 overflow-hidden"
			style:padding="0 {COLUMN_PADDING_X}px"
		> </div>
	{/if}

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
				data-tooltip={commit.summary}
				data-tooltip-shows="when-cut"
				><span style:margin-left="{-messageScrollX}px"
					>{commit.summary}</span
				></span
			>
		{:else}
			<span
				data-testid="commit-row-summary"
				data-message-summary
				class="flex-1 overflow-hidden text-ellipsis whitespace-nowrap"
				data-tooltip={commit.summary}
				data-tooltip-shows="when-cut"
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
				data-tooltip="In current review"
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
					data-tooltip={commit.author_name}
					data-tooltip-shows="when-cut"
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

	{#if columnVisibility.date}
		<div
			data-column="date"
			class="flex-shrink-0 overflow-hidden whitespace-nowrap text-small text-text-muted"
			style:padding="0 {COLUMN_PADDING_X}px"
		>
			{#if !isWip && !isStash}
				<span data-testid="commit-date" {...exactDate(commit.author_timestamp)}
					>{dateLabel}</span
				>
			{/if}
		</div>
	{/if}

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
.search-dim {
	opacity: var(--opacity-search-dim);
}
</style>
