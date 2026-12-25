<script lang="ts">
import ClipboardCheck from "@lucide/svelte/icons/clipboard-check";
import MessageSquare from "@lucide/svelte/icons/message-square";
import type { WindowReview } from "../../lib/review/window-review.svelte.js";
import type { CommentCounts } from "../../lib/tabs/tab-states.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import ButtonGroup from "../../lib/ui/ButtonGroup.svelte";
import CountBadge from "./CountBadge.svelte";

interface Props {
	review: WindowReview;
	comments: CommentCounts;
}

const { review, comments }: Props = $props();

const threadsLabel = $derived(
	review.threadsHidden ? "Show review threads" : "Hide review threads",
);

function pressReview(event: MouseEvent & { currentTarget: HTMLButtonElement }) {
	if (!review.panelShowing && document.activeElement === event.currentTarget) {
		event.currentTarget.blur();
	}

	review.press();
}
</script>

<ButtonGroup>
	<Button
		icon
		joined
		aria-pressed={!review.threadsHidden}
		aria-label={threadsLabel}
		tooltip={threadsLabel}
		onclick={() => void review.hideThreads(!review.threadsHidden)}
	>
		<MessageSquare size={14} />
		{#if comments.view > 0}
			<CountBadge
				count={comments.view}
				tone={comments.viewTone ?? "open"}
				counted="review comments in this view"
			/>
		{/if}
	</Button>
</ButtonGroup>
<Button
	icon
	aria-pressed={review.panelShowing}
	aria-label="Review"
	tooltip="Review"
	onclick={pressReview}
>
	<ClipboardCheck size={14} />
	{#if comments.total > 0}
		<CountBadge
			count={comments.total}
			tone={comments.totalTone ?? "open"}
			counted="review comments in this review"
		/>
	{/if}
</Button>
