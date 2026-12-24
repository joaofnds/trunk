<script lang="ts">
import ClipboardCheck from "@lucide/svelte/icons/clipboard-check";
import MessageSquare from "@lucide/svelte/icons/message-square";
import { emit } from "@tauri-apps/api/event";
import type { ReviewTone } from "../../lib/types.js";
import Button from "../../lib/ui/Button.svelte";
import ButtonGroup from "../../lib/ui/ButtonGroup.svelte";
import CountBadge from "./CountBadge.svelte";

interface Props {
	reviewActive: boolean;
	/** Whether the review panel is on show, and not a diff opened from it. */
	reviewPanelShowing: boolean;
	/** Hides review threads in the graph and the diff. The review panel keeps
	 *  them. */
	reviewThreadsHidden: boolean;
	/** The comments in the view on show. */
	viewCommentCount: number;
	/** The comments in the whole review. */
	reviewCommentCount: number;
	viewCommentTone: ReviewTone | null;
	reviewCommentTone: ReviewTone | null;
	onreviewthreadshiddenchange: (hidden: boolean) => void;
}

let {
	reviewActive,
	reviewPanelShowing,
	reviewThreadsHidden,
	viewCommentCount,
	reviewCommentCount,
	viewCommentTone,
	reviewCommentTone,
	onreviewthreadshiddenchange,
}: Props = $props();

const panelOpen = $derived(reviewActive && reviewPanelShowing);
const threadsLabel = $derived(
	reviewThreadsHidden ? "Show review threads" : "Hide review threads",
);

/** Opens and closes the review. While a diff opened from the review is on show,
 *  it goes back to the panel rather than ending the review. */
function toggleReview(
	event: MouseEvent & { currentTarget: HTMLButtonElement },
) {
	if (!panelOpen && document.activeElement === event.currentTarget) {
		event.currentTarget.blur();
	}

	void emit(
		reviewActive && !reviewPanelShowing ? "review-show-panel" : "review-toggle",
	);
}
</script>

<ButtonGroup>
	<Button
		icon
		joined
		aria-pressed={!reviewThreadsHidden}
		aria-label={threadsLabel}
		tooltip={threadsLabel}
		onclick={() => onreviewthreadshiddenchange?.(!reviewThreadsHidden)}
	>
		<MessageSquare size={14} />
		{#if viewCommentCount > 0}
			<CountBadge
				count={viewCommentCount}
				tone={viewCommentTone ?? "open"}
				counted="review comments in this view"
			/>
		{/if}
	</Button>
</ButtonGroup>
<Button
	icon
	aria-pressed={panelOpen}
	aria-label="Review"
	tooltip="Review"
	onclick={toggleReview}
>
	<ClipboardCheck size={14} />
	{#if reviewCommentCount > 0}
		<CountBadge
			count={reviewCommentCount}
			tone={reviewCommentTone ?? "open"}
			counted="review comments in this review"
		/>
	{/if}
</Button>
