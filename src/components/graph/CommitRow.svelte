<script lang="ts">
import MessageSquare from "@lucide/svelte/icons/message-square";
import { copySha } from "../../lib/clipboard.js";
import type { DiffStat, GraphCommit } from "../../lib/command-replies.js";
import { exactDate } from "../../lib/exact-date.js";
import type { ColumnVisibility } from "../../lib/graph/column-visibility.js";
import type { RowClick } from "../../lib/graph/compare-select.js";
import type { SearchStanding } from "../../lib/graph/graph-search.svelte.js";
import { getMinuteClock } from "../../lib/minute-clock.svelte.js";
import { relativeLabel } from "../../lib/relative-time.js";
import {
	type ReviewTally,
	tallyTotal,
} from "../../lib/review/review-filter.js";
import LinkButton from "../../lib/ui/LinkButton.svelte";
import Avatar from "../Avatar.svelte";
import CommentBadge from "../CommentBadge.svelte";
import ConventionalSummary from "../ConventionalSummary.svelte";
import GraphRowFrame from "./GraphRowFrame.svelte";

interface Props {
	commit: GraphCommit;
	onselect: (oid: string, click: RowClick) => void;
	oncontextmenu: (event: MouseEvent, commit: GraphCommit) => void;
	onenter: () => void;
	onleave: () => void;
	onfocus: () => void;
	columnVisibility: ColumnVisibility;
	selected: boolean;
	standing: SearchStanding | null;
	inReview: boolean;
	isPendingBase: boolean;
	commentTally: ReviewTally | null;
	diffStat: DiffStat | undefined;
	messageScrollX: number;
}

const {
	commit,
	onselect,
	oncontextmenu,
	onenter,
	onleave,
	onfocus,
	columnVisibility,
	selected,
	standing,
	inReview,
	isPendingBase,
	commentTally,
	diffStat,
	messageScrollX,
}: Props = $props();

const clock = getMinuteClock();

const dateLabel = $derived(
	relativeLabel(commit.author_timestamp, { nowMinute: clock.minute }),
);

const mark = $derived.by(() => {
	if (isPendingBase) return "range-start";

	return inReview ? "in-review" : undefined;
});
</script>

<GraphRowFrame
	{selected}
	{standing}
	{mark}
	{columnVisibility}
	{diffStat}
	onselect={(click) => onselect(commit.oid, click)}
	oncontextmenu={(event) => {
		event.preventDefault();
		oncontextmenu(event, commit);
	}}
	{onenter}
	{onleave}
	{onfocus}
>
	{#snippet message()}
		<span
			data-testid="commit-row-summary"
			data-message-summary
			class="flex-1 overflow-hidden text-ellipsis whitespace-nowrap"
			class:italic={commit.is_stash}
			class:text-text-muted={commit.is_stash}
			data-tooltip={commit.summary}
			data-tooltip-shows="when-cut"
			><span style:margin-left="{-messageScrollX}px"
				>{#if commit.is_stash}
					{commit.summary}
				{:else}
					<ConventionalSummary summary={commit.summary} />
				{/if}</span
			></span
		>
		{#if inReview && tallyTotal(commentTally) === 0}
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
	{/snippet}

	{#snippet author()}
		{#if !commit.is_stash}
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
	{/snippet}

	{#snippet date()}
		{#if !commit.is_stash}
			<span data-testid="commit-date" {...exactDate(commit.author_timestamp)}
				>{dateLabel}</span
			>
		{/if}
	{/snippet}

	{#snippet sha()}
		{#if !commit.is_stash}
			<LinkButton
				mono
				truncate
				tone="muted"
				tabindex={-1}
				tooltip="Copy SHA"
				onclick={(event) => {
					event.stopPropagation();
					copySha(commit.oid);
				}}
				onkeydown={(event) => event.stopPropagation()}
				>{commit.short_oid}</LinkButton
			>
		{/if}
	{/snippet}
</GraphRowFrame>
