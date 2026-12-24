<script lang="ts">
import type { Review, ReviewId } from "../../lib/command-replies.js";
import { renameReview } from "../../lib/review/review-actions.js";
import { reviewTitle } from "../../lib/review/review-title.js";
import { selectOnOpen } from "../../lib/select-on-open.js";
import LinkButton from "../../lib/ui/LinkButton.svelte";
import TextField from "../../lib/ui/TextField.svelte";
import { registerUpdateBlocker } from "../../lib/updates/updates-context.js";
import ReviewTitle from "./ReviewTitle.svelte";

const { repoPath, review }: { repoPath: string; review: Review } = $props();

/** The review being renamed, which the field leaves with even when another
 *  review comes on show under it. */
let renaming = $state<ReviewId | null>(null);
let typed = $state("");

function open() {
	renaming = review.id;
	typed = reviewTitle(review);
}

function commit() {
	const id = renaming;
	renaming = null;
	if (id) void renameReview(repoPath, id, typed);
}

function press({ key }: KeyboardEvent) {
	if (key === "Enter") commit();
	if (key === "Escape") renaming = null;
}

registerUpdateBlocker(() =>
	renaming === null ? null : "Finish renaming the review before restarting.",
);
</script>

{#if renaming === review.id}
	<div class="field">
		<TextField
			variant="title"
			bind:value={typed}
			onblur={commit}
			onkeydown={press}
			aria-label="Review title"
			{@attach selectOnOpen}
		/>
	</div>
{:else}
	<h1 class="m-0 min-w-0 truncate text-title font-semibold text-text-strong">
		<LinkButton truncate title="Click to rename" onclick={open}
			><ReviewTitle title={reviewTitle(review)} /></LinkButton
		>
	</h1>
{/if}

<style>
.field {
	width: calc(70 * var(--u));
}
</style>
