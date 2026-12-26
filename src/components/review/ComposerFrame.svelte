<script lang="ts">
import type { Snippet } from "svelte";
import type { Delivery } from "../../lib/command-arguments.js";
import type { Review, ReviewId } from "../../lib/command-replies.js";
import type { CommentAction } from "../../lib/review/review-composer.svelte.js";
import { reviewTitle } from "../../lib/review/review-title.js";
import Badge from "../../lib/ui/Badge.svelte";
import Keycap from "../../lib/ui/Keycap.svelte";
import CommentEditor from "./CommentEditor.svelte";

interface Props {
	heading: Snippet;
	activeReview: Pick<Review, "id" | "title"> | null;
	activeReviewId: ReviewId | null;
	oncopyreviewid: (id: ReviewId) => void;
	newReviewName?: string;
	placeholder: string;
	text: string;
	busy: CommentAction | null;
	batchHeld: boolean;
	submitLabel: string;
	submitDisabled: boolean;
	onsubmit: (delivery: Delivery) => void;
	oncancel: () => void;
	oninput?: () => void;
	onescape?: () => void;
	editorVariant?: "flush" | "fill" | "footer";
	extendHint?: boolean;
}

let {
	heading,
	activeReview,
	activeReviewId,
	oncopyreviewid,
	newReviewName = "a new review",
	placeholder,
	text = $bindable(),
	busy,
	batchHeld,
	submitLabel,
	submitDisabled,
	onsubmit,
	oncancel,
	oninput,
	onescape,
	editorVariant = "flush",
	extendHint = false,
}: Props = $props();

const headingId = $props.id();
const landingReviewId = $derived(activeReview?.id ?? activeReviewId);
</script>

<fieldset
	class="comment-composer"
	class:footer-composer={editorVariant === "footer"}
	aria-labelledby={headingId}
>
	<header class="composer-header">
		<span class="composer-preview" id={headingId}>{@render heading()}</span>
		<p class="composer-landing">
			Lands in
			{#if landingReviewId}
				<Badge
					tooltip="Copy review ID"
					tabindex={0}
					onclick={() => oncopyreviewid(landingReviewId)}
					>{landingReviewId}</Badge
				>
				{#if activeReview}
					<span class="composer-landing-name">{reviewTitle(activeReview)}</span>
				{/if}
			{:else}
				<span class="composer-landing-name">{newReviewName}</span>
			{/if}
		</p>
	</header>
	<CommentEditor
		bind:text
		label="Comment"
		{placeholder}
		{busy}
		{batchHeld}
		{submitLabel}
		{submitDisabled}
		{onsubmit}
		{oncancel}
		{oninput}
		{onescape}
		variant={editorVariant}
	>
		{#snippet hint()}
			{#if extendHint}
				<Keycap>⇧</Keycap>
				click a line number to extend ·{" "}
			{/if}
		{/snippet}
	</CommentEditor>
</fieldset>

<style>
.comment-composer {
	display: flex;
	min-width: 0;
	margin: 0;
	padding: 0;
	flex-direction: column;
	width: 100%;
	box-sizing: border-box;
	background: var(--color-comment-card-bg);
	border: 1px solid var(--color-accent-border);
	border-radius: var(--radius);
	box-shadow: 0 0 0 2px var(--color-accent-bg);
	overflow: hidden;
}

.composer-header {
	display: flex;
	flex-wrap: wrap;
	align-items: center;
	gap: var(--space-1) var(--space-2);
	min-height: var(--control-h);
	padding: var(--space-1) var(--space-3);
	background: var(--color-comment-card-header-bg);
	box-shadow: var(--shadow-hairline);
}

.composer-preview {
	display: flex;
	align-items: center;
	gap: var(--space-2);
	color: var(--color-text-strong);
	font-size: var(--text-callout);
	font-weight: var(--weight-medium);
	white-space: nowrap;
}

.footer-composer .composer-preview {
	min-width: 0;
	white-space: normal;
	overflow-wrap: anywhere;
}

.composer-landing {
	display: flex;
	align-items: center;
	gap: var(--space-2);
	margin: 0 0 0 auto;
	min-width: 0;
	white-space: nowrap;
	color: var(--color-text-subtle);
	font-size: var(--text-small);
}

.composer-landing-name {
	overflow: hidden;
	text-overflow: ellipsis;
	color: var(--color-text);
	font-weight: var(--weight-medium);
}
</style>
