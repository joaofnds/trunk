<script lang="ts">
import Archive from "@lucide/svelte/icons/archive";
import Ellipsis from "@lucide/svelte/icons/ellipsis";
import Plus from "@lucide/svelte/icons/plus";
import type { Review, ReviewId } from "../../lib/command-replies.js";
import { type MenuOpener, popupMenu } from "../../lib/native-menu.js";
import { plural } from "../../lib/plural.js";
import { asksInPlace } from "../../lib/review/asks-in-place.js";
import {
	activateReview,
	archiveReview,
	deleteReview,
	startNewReview,
	unarchiveReview,
} from "../../lib/review/review-actions.js";
import type { ReviewComments } from "../../lib/review/review-comments.svelte.js";
import { ReviewRenaming } from "../../lib/review/review-renaming.svelte.js";
import { reviewTitle } from "../../lib/review/review-title.js";
import { selectOnOpen } from "../../lib/review/select-on-open.js";
import { singleClick } from "../../lib/single-click.js";
import Badge from "../../lib/ui/Badge.svelte";
import Button from "../../lib/ui/Button.svelte";
import CancelConfirm from "../../lib/ui/CancelConfirm.svelte";
import FoldChevron from "../../lib/ui/FoldChevron.svelte";
import PaneBar from "../../lib/ui/PaneBar.svelte";
import Radio from "../../lib/ui/Radio.svelte";
import Row from "../../lib/ui/Row.svelte";
import RowAction from "../../lib/ui/RowAction.svelte";
import TextField from "../../lib/ui/TextField.svelte";
import ReviewTitle from "./ReviewTitle.svelte";
import StatePill from "./StatePill.svelte";

interface Props {
	repoPath: string;
	reviewComments: ReviewComments;
}

const { repoPath, reviewComments }: Props = $props();

const reviews = $derived(reviewComments.reviews.filter((r) => !r.archived));
const archivedReviews = $derived(
	reviewComments.reviews.filter((r) => r.archived),
);
let archivedOpen = $state(false);
const activeReviewId = $derived(reviewComments.activeReviewId);
const shownReviewId = $derived(reviewComments.shownReviewId);

function activate(id: ReviewId) {
	if (id === activeReviewId) return;

	void activateReview(repoPath, id);
}

const renaming = new ReviewRenaming(() => repoPath);
let deleteConfirmingId = $state<ReviewId | null>(null);

function openMenu(review: Review, opener: MenuOpener) {
	const putAway = review.archived
		? { text: "Unarchive", action: () => unarchiveReview(repoPath, review.id) }
		: { text: "Archive", action: () => archiveReview(repoPath, review.id) };
	const askToDelete = () => {
		deleteConfirmingId = review.id;
	};

	void popupMenu(
		[
			[{ text: "Rename", action: () => renaming.open(review) }, putAway],
			[{ text: "Delete", action: askToDelete }],
		],
		opener,
	);
}

function openMenuAt(event: MouseEvent, review: Review) {
	event.preventDefault();
	openMenu(review, event);
}

function cancelDelete() {
	deleteConfirmingId = null;
}

function confirmDelete(id: ReviewId) {
	deleteConfirmingId = null;
	void deleteReview(repoPath, id);
}

function deletePrompt(review: Review): string {
	const threads =
		review.thread_count === 0
			? ""
			: ` and its ${plural(review.thread_count, "thread")}`;
	const agent = review.visible_to_agent ? " The agent loses access to it." : "";

	return `${threads}?${agent} This cannot be undone.`;
}
</script>

{#snippet reviewItem(review: Review)}
	{@const isActive = review.id === activeReviewId}
	{@const isShown = review.id === shownReviewId}
	<li
		class={[
			"review-item mx-2 rounded transition-colors motion-reduce:transition-none",
			isShown ? "bg-selected-row" : "hover:bg-hover",
			renaming.holds(review) ? "items-center" : "items-start",
		]}
	>
		<span class={["flex pl-2", renaming.holds(review) || "pt-2"]}>
			{#if review.archived}
				<span
					class="inline-flex text-text-subtle"
					data-tooltip="Archived: unarchive to make it active"
					><Archive size={14} aria-hidden="true" /></span
				>
			{:else}
				<Radio
					checked={isActive}
					aria-label="Active review {review.id}"
					tooltip={isActive ? "Active: new comments land here" : "Make active"}
					onclick={() => activate(review.id)}
				/>
			{/if}
		</span>
		{#if renaming.holds(review)}
			<div class="py-1 pr-2">
				<TextField
					bind:value={renaming.typed}
					onblur={renaming.commit}
					onkeydown={renaming.press}
					aria-label="Review title"
					{@attach selectOnOpen}
				/>
			</div>
		{:else}
			<Row
				variant="entry"
				reveal="fade"
				hover={false}
				onclick={() => reviewComments.select(review.id)}
				ondblclick={() => renaming.open(review)}
				oncontextmenu={(event) => openMenuAt(event, review)}
				onkeydown={(event) => {
					if (event.key === "F2") {
						event.preventDefault();
						renaming.open(review);
					}
				}}
				tooltip="Click to show · double-click or F2 to rename"
				aria-label="Show review {review.id}"
				aria-current={isShown ? "true" : undefined}
			>
				<span
					class="min-w-0 font-medium text-text-strong line-clamp-2 whitespace-normal wrap-anywhere text-pretty"
					><ReviewTitle title={reviewTitle(review)} /></span
				>
				{#snippet detail()}
					<span
						class="flex flex-1 flex-wrap items-center gap-x-2 gap-y-1 min-w-0 font-mono text-caption text-text-subtle"
					>
						<span>{review.id}</span>
						{#if review.thread_count > 0}
							<StatePill review={review.state} />
						{/if}
						<span
							class="ml-auto"
							data-tooltip="{review.unresolved_count} unresolved of {review.thread_count}"
							>{review.unresolved_count > 0
								? `${review.unresolved_count}/${review.thread_count}`
								: review.thread_count}</span
						>
					</span>
				{/snippet}
				{#snippet actions()}
					<RowAction
						size="compact"
						onclick={({ currentTarget }) =>
							openMenu(review, currentTarget.getBoundingClientRect())}
						oncontextmenu={(event) => openMenuAt(event, review)}
						aria-label="More actions for review {review.id}"
						aria-haspopup="menu"
						tooltip="More actions"
					>
						<Ellipsis />
					</RowAction>
				{/snippet}
			</Row>
		{/if}
		{#if deleteConfirmingId === review.id}
			<fieldset
				{@attach asksInPlace(cancelDelete)}
				aria-label="Delete {reviewTitle(review)}?"
				class="col-span-full mx-2 mb-2 flex flex-col gap-2 rounded border border-danger-border bg-danger-bg p-2 text-small leading-normal text-text"
			>
				<p class="wrap-anywhere">
					Delete
					<b class="font-semibold text-text-strong">{reviewTitle(review)}</b
					><span>{deletePrompt(review)}</span>
				</p>
				<CancelConfirm
					size="sm"
					cancel={{ onclick: cancelDelete }}
					confirm={{
						label: "Delete Review",
						tone: "danger",
						onclick: () => confirmDelete(review.id),
					}}
				/>
			</fieldset>
		{/if}
	</li>
{/snippet}

<nav
	aria-label="Reviews"
	class="flex flex-col flex-1 min-h-0 bg-surface text-callout"
>
	<PaneBar>
		<h2 class="flex items-center gap-2 text-callout font-semibold text-text">
			Reviews
			<Badge variant="label" tone="muted">{reviews.length}</Badge>
		</h2>
		{#snippet actions()}
			<Button
				size="sm"
				variant="ghost"
				onclick={(event) =>
					singleClick(event, () => startNewReview(repoPath, reviewComments))}
				aria-label="New review"
				tooltip="New review (becomes active)"
			>
				<Plus />
				<span>New</span>
			</Button>
		{/snippet}
	</PaneBar>
	<ul class="flex flex-col gap-px flex-1 min-h-0 overflow-auto py-1">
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
					<FoldChevron open={archivedOpen} />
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
			class="flex items-center gap-2 shrink-0 py-2 px-3 shadow-hairline text-small text-text-subtle"
		>
			<Radio variant="mark" checked />
			Active review. New comments land here.
		</p>
	{/if}
</nav>

<style>
.review-item {
	display: grid;
	grid-template-columns: auto minmax(0, 1fr);
}
</style>
