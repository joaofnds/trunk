<script lang="ts">
import type { Snippet } from "svelte";
import { copyText } from "../../lib/clipboard.js";
import type { Delivery } from "../../lib/command-arguments.js";
import type { Review } from "../../lib/command-replies.js";
import { holdsBatch, newCommentBatch } from "../../lib/review/batch.js";
import type { CommentDraft } from "../../lib/review/comment-draft.js";
import { reviewTitle } from "../../lib/review/review-title.js";
import Badge from "../../lib/ui/Badge.svelte";
import CommentEditor, { type EscapeKey } from "./CommentEditor.svelte";

interface Props {
	heading: Snippet;
	activeReview: Pick<Review, "id" | "title" | "pending_count"> | null;
	placeholder: string;
	draft: CommentDraft;
	submitLabel: string;
	onsubmit: (delivery: Delivery) => void;
	oncancel: () => void;
	escapeKey: EscapeKey;
	editorVariant?: "flush" | "fill" | "footer";
	hint?: Snippet | undefined;
}

const {
	heading,
	activeReview,
	placeholder,
	draft,
	submitLabel,
	onsubmit,
	oncancel,
	escapeKey,
	editorVariant = "flush",
	hint,
}: Props = $props();

const headingId = $props.id();
const headingFit = $derived(
	editorVariant === "footer" ? "min-w-0 wrap-anywhere" : "whitespace-nowrap",
);
const landing = $derived(
	activeReview ? reviewTitle(activeReview) : "a new review",
);
</script>

<fieldset
	data-testid="comment-composer"
	class="ringed flex w-full min-w-0 flex-col overflow-hidden rounded border border-accent-border bg-comment-card-bg"
	aria-labelledby={headingId}
>
	<header
		class="flex min-h-control flex-wrap items-center gap-x-2 gap-y-1 px-3 py-1 bg-comment-card-header-bg shadow-hairline"
	>
		<span
			data-testid="composer-heading"
			class={[
				"flex items-center gap-2 text-callout leading-normal font-medium text-text-strong",
				headingFit,
			]}
			id={headingId}
			>{@render heading()}</span
		>
		<p
			data-testid="composer-landing"
			class="ml-auto flex min-w-0 items-center gap-2 text-small whitespace-nowrap text-text-subtle"
		>
			Lands in
			{#if activeReview}
				<Badge
					tooltip="Copy review ID"
					onclick={() => void copyText(activeReview.id)}
					>{activeReview.id}</Badge
				>
			{/if}
			<span
				data-tooltip={landing}
				data-tooltip-shows="when-cut"
				class="overflow-hidden text-ellipsis text-text font-medium"
				>{landing}</span
			>
		</p>
	</header>
	<CommentEditor
		{draft}
		label="Comment"
		{placeholder}
		batch={newCommentBatch(holdsBatch(activeReview))}
		{submitLabel}
		{onsubmit}
		{oncancel}
		{escapeKey}
		variant={editorVariant}
		{hint}
	/>
</fieldset>

<style>
.ringed {
	box-shadow: 0 0 0 2px var(--color-accent-bg);
}
</style>
