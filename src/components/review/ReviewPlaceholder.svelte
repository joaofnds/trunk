<script lang="ts">
import ClipboardCheck from "@lucide/svelte/icons/clipboard-check";
import MessageSquare from "@lucide/svelte/icons/message-square";
import Plus from "@lucide/svelte/icons/plus";
import { startNewReview } from "../../lib/review/review-actions.js";
import type { ReviewComments } from "../../lib/review/review-comments.svelte.js";
import { singleClick } from "../../lib/single-click.js";
import Button from "../../lib/ui/Button.svelte";
import ReviewEmpty from "./ReviewEmpty.svelte";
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

{#snippet message()}
	<MessageSquare size={16} />
{/snippet}

<!-- What the panel says while it has no thread to show: why, and what to do
     about it. -->
{#if reviewComments.shownReadState === "pending"}
	<p role="status" class="m-0 px-4 py-6 text-text-muted">
		{review ? "Reading this review…" : "Reading this repository's reviews…"}
	</p>
{:else if reviewComments.shownReadState === "failed"}
	<div
		role="alert"
		class="flex flex-col items-start gap-2 px-4 py-6 text-text-muted"
	>
		{review
			? "This review's threads could not be read."
			: "This repository's review store could not be read."}
		<Button size="base" onclick={() => reviewComments.refresh()}>Retry</Button>
	</div>
{:else if reviewComments.reviews.length === 0}
	<ReviewEmpty title="No reviews in this repository">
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
				onclick={(e) =>
					singleClick(e, () => startNewReview(repoPath, reviewComments))}
			>
				<Plus size={14} aria-hidden="true" />New review
			</Button>
		{/snippet}
	</ReviewEmpty>
{:else if !review}
	<ReviewEmpty title="No review is active" icon={message}>
		<p>
			Your next comment starts a new review. Pick one from the list to read it.
		</p>
		<WaysToComment />
	</ReviewEmpty>
{:else}
	<ReviewEmpty
		title={active
			? "This review is active and empty"
			: "No comments in this review"}
		icon={message}
	>
		<p>
			{fillsHow}
			The agent reads each comment as soon as you add it, or when you send the
			batch you hold it in.
		</p>
		<WaysToComment />
	</ReviewEmpty>
{/if}
