<script lang="ts">
import { registerUpdateBlocker } from "../lib/updates-context.js";
// The repo's reviews, one row each, in the left pane while review mode holds the
// window. Pressing a row shows that review; the radio beside it makes it the
// active one, where new comments land. Archived reviews fold under their own
// heading at the foot.

import Archive from "@lucide/svelte/icons/archive";
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import Pencil from "@lucide/svelte/icons/pencil";
import Plus from "@lucide/svelte/icons/plus";
import Trash2 from "@lucide/svelte/icons/trash-2";
import { errorMessage } from "../lib/error-report.js";
import { safeInvoke } from "../lib/invoke.js";
import {
	activateReview,
	renameReview,
	startNewReview,
} from "../lib/review-actions.js";
import type { ReviewCommentsManager } from "../lib/review-comments.svelte.js";
import { reviewTitle } from "../lib/review-title.js";
import { selectOnOpen } from "../lib/select-on-open.js";
import { singleClick } from "../lib/single-click.js";
import { showToast } from "../lib/toast.svelte.js";
import type { Review } from "../lib/types.js";
import Badge from "../lib/ui/Badge.svelte";
import Button from "../lib/ui/Button.svelte";
import Radio from "../lib/ui/Radio.svelte";
import Row from "../lib/ui/Row.svelte";
import RowAction from "../lib/ui/RowAction.svelte";
import ReviewTitle from "./review/ReviewTitle.svelte";
import StatePill from "./review/StatePill.svelte";

interface Props {
	repoPath: string;
	reviewComments: ReviewCommentsManager;
}

let { repoPath, reviewComments }: Props = $props();

const reviews = $derived(reviewComments.reviews.filter((r) => !r.archived));
const archivedReviews = $derived(
	reviewComments.reviews.filter((r) => r.archived),
);
let archivedOpen = $state(false);
const activeReviewId = $derived(reviewComments.activeReviewId);
const shownReviewId = $derived(reviewComments.shownReviewId);

function activate(id: string) {
	if (id === activeReviewId) return;
	void activateReview(repoPath, id);
}

let renamingId = $state<string | null>(null);
let renameText = $state("");

function openRename(review: Review) {
	renamingId = review.id;
	renameText = reviewTitle(review);
}

function renameKeys(event: KeyboardEvent) {
	if (event.key === "Enter") commitRename();
	if (event.key === "Escape") renamingId = null;
}

function commitRename() {
	const id = renamingId;
	renamingId = null;
	if (id) void renameReview(repoPath, id, renameText);
}

let deleteConfirmingId = $state<string | null>(null);

async function deleteReview(id: string) {
	deleteConfirmingId = null;
	try {
		await safeInvoke("delete_review", { path: repoPath, reviewId: id });
	} catch (e) {
		showToast(errorMessage(e, "Failed to delete review"), "error");
	}
}

function deletePrompt(review: Review): string {
	const threads =
		review.thread_count === 0
			? ""
			: ` and its ${review.thread_count} ${review.thread_count === 1 ? "thread" : "threads"}`;
	const agent = review.visible_to_agent ? " The agent loses access to it." : "";
	return `${threads}?${agent} This can’t be undone.`;
}
registerUpdateBlocker(() =>
	renamingId !== null ? "Finish renaming the review before restarting." : null,
);
</script>

{#snippet reviewItem(review: Review)}
	{@const isActive = review.id === activeReviewId}
	{@const isShown = review.id === shownReviewId}
	<li
		class={[
			"review-item mx-2 rounded transition-colors motion-reduce:transition-none",
			isShown ? "bg-selected-row" : "hover:bg-hover",
		]}
		class:review-item-renaming={renamingId === review.id}
	>
		<span class="review-item-radio">
			{#if review.archived}
				<span
					class="inline-flex text-text-subtle"
					title="Archived: unarchive to make it active"
					><Archive size={14} aria-hidden="true" /></span
				>
			{:else}
				<Radio
					checked={isActive}
					aria-label="Active review {review.id}"
					title={isActive ? "Active: new comments land here" : "Make active"}
					onclick={() => activate(review.id)}
				/>
			{/if}
		</span>
		{#if renamingId === review.id}
			<div class="py-1 pr-2">
				<input
					bind:value={renameText}
					onblur={commitRename}
					onkeydown={renameKeys}
					aria-label="Review title"
					use:selectOnOpen
					class="w-full bg-bg text-text shadow-field rounded outline-none h-control py-0 px-2 text-callout"
				>
			</div>
		{:else}
			<Row
				variant="entry"
				reveal="fade"
				hover={false}
				onclick={() => reviewComments.select(review.id)}
				ondblclick={() => openRename(review)}
				onkeydown={(e) => {
					if (e.key === "F2") {
						e.preventDefault();
						openRename(review);
					}
				}}
				title="Click to show · double-click or F2 to rename"
				aria-label="Show review {review.id}"
				aria-current={isShown ? "true" : undefined}
			>
				<span
					class="min-w-0 font-medium text-text-strong line-clamp-2 whitespace-normal text-pretty"
					><ReviewTitle title={reviewTitle(review)} /></span
				>
				{#snippet detail()}
					<span
						class="flex flex-1 flex-wrap items-center gap-x-2 gap-y-1 min-w-0 font-mono text-caption text-text-subtle"
					>
						<span>{review.id}</span>
						<StatePill review={review.state} />
						<span
							class="ml-auto"
							title="{review.unresolved_count} unresolved of {review.thread_count}"
							>{review.unresolved_count > 0
								? `${review.unresolved_count}/${review.thread_count}`
								: review.thread_count}</span
						>
					</span>
				{/snippet}
				{#snippet actions()}
					<RowAction
						size="compact"
						onclick={() => openRename(review)}
						aria-label="Rename review {review.id}"
						title="Rename"
					>
						<Pencil size={12} />
					</RowAction>
					<RowAction
						size="compact"
						tone="destructive"
						onclick={() => {
							deleteConfirmingId = review.id;
						}}
						aria-label="Delete review {review.id}"
						title="Delete review"
					>
						<Trash2 size={12} />
					</RowAction>
				{/snippet}
			</Row>
		{/if}
		{#if deleteConfirmingId === review.id}
			<fieldset
				aria-label="Delete {reviewTitle(review)}?"
				class="review-confirm flex flex-col gap-2 m-0 p-2 rounded text-small leading-normal text-text"
			>
				<p class="m-0">
					Delete
					<b class="font-semibold text-text-strong">{reviewTitle(review)}</b
					><span>{deletePrompt(review)}</span>
				</p>
				<div class="flex justify-end gap-2">
					<Button
						size="sm"
						variant="ghost"
						onclick={() => {
							deleteConfirmingId = null;
						}}
						>Cancel</Button
					>
					<Button
						size="sm"
						variant="danger"
						onclick={() => deleteReview(review.id)}
						>Delete review</Button
					>
				</div>
			</fieldset>
		{/if}
	</li>
{/snippet}

<nav
	aria-label="Reviews"
	class="flex flex-col flex-1 min-h-0 bg-surface text-callout"
>
	<div class="flex items-center gap-2 h-bar shrink-0 pl-3 pr-1 shadow-hairline">
		<h2
			class="flex flex-1 items-center gap-2 m-0 text-callout font-semibold text-text"
		>
			Reviews
			<Badge variant="label" tone="muted">{reviews.length}</Badge>
		</h2>
		<Button
			size="sm"
			variant="ghost"
			onclick={(e) =>
				singleClick(e, () => startNewReview(repoPath, reviewComments))}
			aria-label="New review"
			title="New review (becomes active)"
		>
			<Plus size={12} />
			<span>New</span>
		</Button>
	</div>
	<ul
		class="flex flex-col gap-px flex-1 min-h-0 overflow-auto list-none m-0 py-1 px-0"
	>
		{#each reviews as review (review.id)}
			{@render reviewItem(review)}
		{/each}
		{#if archivedReviews.length > 0}
			<li>
				<Row
					variant="header"
					tone="muted"
					aria-expanded={archivedOpen}
					onclick={() => {
						archivedOpen = !archivedOpen;
					}}
				>
					{#if archivedOpen}
						<ChevronDown size={12} aria-hidden="true" />
					{:else}
						<ChevronRight size={12} aria-hidden="true" />
					{/if}
					<span class="text-callout font-semibold text-text">Archived</span>
					<Badge variant="label" tone="muted">{archivedReviews.length}</Badge>
				</Row>
			</li>
			{#if archivedOpen}
				{#each archivedReviews as review (review.id)}
					{@render reviewItem(review)}
				{/each}
			{/if}
		{/if}
	</ul>
	{#if reviews.length > 0}
		<p
			class="flex items-center gap-2 shrink-0 m-0 py-2 px-3 shadow-hairline text-small text-text-subtle"
		>
			<Radio variant="mark" checked />
			Active review. New comments land here.
		</p>
	{/if}
</nav>

<style>
/* A review in the list: the radio that makes it active, beside the row that
   shows it, and under both the delete confirmation when it is asked for. The
   item paints the hover and the shown color across all three, and the row
   paints none, since a second shade behind the row alone would ring the radio's
   column in the first. */
.review-item {
	display: grid;
	grid-template-columns: auto minmax(0, 1fr);
	align-items: start;
}
.review-item-radio {
	display: flex;
	padding: var(--space-2) 0 0 var(--space-2);
}
/* The radio sits on the title's first line, and on the title field's middle
   while the field replaces it. */
.review-item-renaming {
	align-items: center;
}
.review-item-renaming .review-item-radio {
	padding-top: 0;
}
.review-confirm {
	grid-column: 1 / -1;
	margin: 0 var(--space-2) var(--space-2);
	background: var(--color-danger-bg);
	border: 1px solid var(--color-danger-border);
}
</style>
