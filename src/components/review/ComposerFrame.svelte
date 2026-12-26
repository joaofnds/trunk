<script lang="ts">
import type { Snippet } from "svelte";
import { copyText } from "../../lib/clipboard.js";
import type { Delivery } from "../../lib/command-arguments.js";
import type { Review } from "../../lib/command-replies.js";
import { holdsBatch } from "../../lib/review/batch.js";
import type { CommentAction } from "../../lib/review/review-composer.svelte.js";
import { reviewTitle } from "../../lib/review/review-title.js";
import Badge from "../../lib/ui/Badge.svelte";
import Keycap from "../../lib/ui/Keycap.svelte";
import CommentEditor from "./CommentEditor.svelte";

interface Props {
	heading: Snippet;
	activeReview: Pick<Review, "id" | "title" | "pending_count"> | null;
	placeholder: string;
	text: string;
	busy: CommentAction | null;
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
	placeholder,
	text = $bindable(),
	busy,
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
const landing = $derived(
	activeReview ? reviewTitle(activeReview) : "a new review",
);
</script>

<fieldset
	data-testid="comment-composer"
	class="comment-composer"
	class:footer-composer={editorVariant === "footer"}
	aria-labelledby={headingId}
>
	<header class="composer-header">
		<span
			data-testid="composer-heading"
			class="composer-heading flex items-center gap-2 text-callout leading-normal font-medium whitespace-nowrap text-text-strong"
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
					tabindex={0}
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
		bind:text
		label="Comment"
		{placeholder}
		{busy}
		batchHeld={holdsBatch(activeReview)}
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

.footer-composer .composer-heading {
	min-width: 0;
	white-space: normal;
	overflow-wrap: anywhere;
}
</style>
