<script lang="ts">
import type { DiffStat } from "../../lib/command-replies.js";
import type { ColumnVisibility } from "../../lib/graph/column-visibility.js";
import type { WipRowView } from "../../lib/graph/wip-row-view.js";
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
	wip: WipRowView;
	onselect: () => void;
	onenter: () => void;
	onleave: () => void;
	onfocus: () => void;
}

const {
	selected,
	passedBySearch,
	columnVisibility,
	diffStat,
	commentTally,
	wip,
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
		<UncommittedSummary {wip} {onfocus} />
		<CommentBadge tally={commentTally} />
	{/snippet}
</GraphRowFrame>
