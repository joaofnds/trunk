<script lang="ts">
import type { DiffStat } from "../../lib/command-replies.js";
import type { ColumnVisibility } from "../../lib/graph/column-visibility.js";
import type { WipStats } from "../../lib/graph/wip-badges.js";
import type { ReviewTally } from "../../lib/review/review-filter.js";
import CommentBadge from "../CommentBadge.svelte";
import GraphRowFrame from "./GraphRowFrame.svelte";
import UncommittedSummary from "./UncommittedSummary.svelte";

interface Props {
	selected: boolean;
	passedBySearch: boolean;
	columnVisibility: ColumnVisibility;
	diffStat: DiffStat | undefined;
	commentTally: ReviewTally;
	wipMessage: string;
	wipStats: WipStats;
	draftSummaryFocused: boolean;
	onfocusdraftsummary: () => void;
	onselect: () => void;
	onenter: () => void;
	onleave: () => void;
	onfocus: () => void;
}

let {
	selected,
	passedBySearch,
	columnVisibility,
	diffStat,
	commentTally,
	wipMessage,
	wipStats,
	draftSummaryFocused,
	onfocusdraftsummary,
	onselect,
	onenter,
	onleave,
	onfocus,
}: Props = $props();
</script>

<GraphRowFrame
	{selected}
	standing={passedBySearch ? "passed-by" : null}
	{columnVisibility}
	{diffStat}
	onselect={() => onselect()}
	{onenter}
	{onleave}
	{onfocus}
>
	{#snippet message()}
		<UncommittedSummary
			summary={wipMessage}
			stats={wipStats}
			draftFocused={draftSummaryFocused}
			onedit={onfocusdraftsummary}
			{onfocus}
		/>
		<CommentBadge tally={commentTally} />
	{/snippet}
</GraphRowFrame>
