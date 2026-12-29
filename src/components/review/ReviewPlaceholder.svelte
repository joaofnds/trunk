<script lang="ts">
import ClipboardCheck from "@lucide/svelte/icons/clipboard-check";
import MessageSquare from "@lucide/svelte/icons/message-square";
import Plus from "@lucide/svelte/icons/plus";
import { startNewReview } from "../../lib/review/review-actions.js";
import type { ReviewComments } from "../../lib/review/review-comments.svelte.js";
import { singleClick } from "../../lib/single-click.js";
import Button from "../../lib/ui/Button.svelte";
import EmptyState from "../../lib/ui/EmptyState.svelte";
import PaneMessage from "../../lib/ui/PaneMessage.svelte";
import WaysToComment from "./WaysToComment.svelte";

const {
	repoPath,
	reviewComments,
}: { repoPath: string; reviewComments: ReviewComments } = $props();

const review = $derived(reviewComments.shownReview);
const active = $derived(review?.id === reviewComments.activeReviewId);

const fillsHow = $derived.by(() => {
	if (active) return "New comments you write anywhere in this repo land here.";

	return review?.archived
		? "Unarchive it to collect new comments here."
		: "Make it active to collect new comments here.";
});
</script>

{#snippet messageIcon()}
	<MessageSquare size={16} />
{/snippet}

{#if reviewComments.shownReadState === "pending"}
	<PaneMessage tone="busy">
		{review ? "Reading this review…" : "Reading this repository's reviews…"}
	</PaneMessage>
{:else if reviewComments.shownReadState === "failed"}
	<PaneMessage tone="fault">
		{review
			? "This review's threads could not be read."
			: "This repository's review store could not be read."}
		{#snippet actions()}
			<Button size="base" onclick={() => reviewComments.refresh()}
				>Retry</Button
			>
		{/snippet}
	</PaneMessage>
{:else if reviewComments.reviews.length === 0}
	<EmptyState title="No reviews in this repository">
		{#snippet icon()}
			<ClipboardCheck size={16} />
		{/snippet}
		<p>
			A review collects comment threads on commits and uncommitted work. An
			agent reads each comment through the trunk CLI as soon as you add it,
			replies, and claims fixes for you to confirm.
		</p>
		<p>Your first comment starts a review automatically.</p>
		<WaysToComment />
		{#snippet actions()}
			<Button
				variant="primary"
				size="base"
				onclick={(event) =>
					singleClick(event, () => startNewReview(repoPath, reviewComments))}
			>
				<Plus aria-hidden="true" />New Review
			</Button>
		{/snippet}
	</EmptyState>
{:else if !review}
	<EmptyState title="No review is active" icon={messageIcon}>
		<p>
			Your next comment starts a new review. Pick one from the list to read it.
		</p>
		<WaysToComment />
	</EmptyState>
{:else}
	<EmptyState
		title={active
			? "This review is active and empty"
			: "No comments in this review"}
		icon={messageIcon}
	>
		<p>
			{fillsHow}
			The agent reads each comment as soon as you add it, or when you send the
			batch you hold it in.
		</p>
		<WaysToComment />
	</EmptyState>
{/if}
