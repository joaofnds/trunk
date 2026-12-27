<script lang="ts">
import Archive from "@lucide/svelte/icons/archive";
import Copy from "@lucide/svelte/icons/copy";
import File from "@lucide/svelte/icons/file";
import { copyText } from "../../lib/clipboard.js";
import type { Review } from "../../lib/command-replies.js";
import { plural } from "../../lib/plural.js";
import { holdsBatch } from "../../lib/review/batch.js";
import {
	activateReview,
	archiveReview,
	unarchiveReview,
} from "../../lib/review/review-actions.js";
import type { ShownThreads } from "../../lib/review/shown-threads.svelte.js";
import Badge from "../../lib/ui/Badge.svelte";
import Button from "../../lib/ui/Button.svelte";
import Radio from "../../lib/ui/Radio.svelte";
import ReviewName from "./ReviewName.svelte";
import ReviewSend from "./ReviewSend.svelte";
import ReviewStateTally from "./ReviewStateTally.svelte";
import ReviewThreadFilter from "./ReviewThreadFilter.svelte";
import StatePill from "./StatePill.svelte";
import UnreadMark from "./UnreadMark.svelte";

interface Props {
	repoPath: string;
	review: Review | null;
	active: boolean;
	threads: ShownThreads;
	hasThreads: boolean;
	unreadCount: number;
	oncopy: () => void;
	oncommentonfile: () => void;
}

const {
	repoPath,
	review,
	active,
	threads,
	hasThreads,
	unreadCount,
	oncopy,
	oncommentonfile,
}: Props = $props();

let filter = $state<ReviewThreadFilter>();

export function focusFilter() {
	filter?.focus();
}

const holdsThreads = $derived(review !== null && review.thread_count > 0);
const copied = $derived(threads.toCopy.length);
const copyCount = $derived(
	plural(copied, threads.searching ? "Shown Thread" : "Thread"),
);
const copies = $derived(
	threads.searching
		? "Copy the shown threads as a prompt for an agent"
		: "Copy the threads in this state preset as a prompt for an agent",
);
</script>

{#snippet dot()}
	<span class="text-text-disabled" aria-hidden="true">·</span>
{/snippet}

{#snippet actions()}
	<Button
		size="base"
		onclick={oncommentonfile}
		tooltip="Comment on any tracked file, including one no change touches"
	>
		<File />
		<span>Comment on a File…</span>
	</Button>
	{#if holdsThreads}
		<Button
			size="base"
			onclick={oncopy}
			tooltip={copies}
			disabledReason={copied === 0 ? "No threads shown to copy" : undefined}
		>
			<Copy />
			<span>Copy {copyCount}</span>
		</Button>
	{/if}
	{#if review && !review.archived}
		<Button
			size="base"
			onclick={() => archiveReview(repoPath, review.id)}
			tooltip="Put this review away from the list and the agent"
		>
			<Archive />
			<span>Archive</span>
		</Button>
	{/if}
	{#if review && holdsBatch(review)}
		<ReviewSend {repoPath} {review} filtered={threads.hiddenCount > 0} />
	{/if}
{/snippet}

{#snippet standing(review: Review)}
	{#if review.archived}
		<span class="font-medium text-text-muted">Archived</span>
		<Button size="base" onclick={() => unarchiveReview(repoPath, review.id)}
			>Unarchive</Button
		>
	{:else if active}
		<span class="inline-flex items-center gap-1 font-medium text-accent-strong">
			<Radio variant="mark" checked />
			Active
		</span>
	{:else}
		<Button size="base" onclick={() => activateReview(repoPath, review.id)}
			>Make Active</Button
		>
	{/if}
	{#if holdsThreads}
		{@render dot()}
		<span
			>{review.visible_to_agent
				? "Visible to the agent"
				: "Not visible to the agent"}</span
		>
	{/if}
	{#if unreadCount > 0}
		{@render dot()}
		<UnreadMark>{plural(unreadCount, "unread thread")}</UnreadMark>
	{/if}
{/snippet}

<header
	class={[
		"flex flex-col gap-2 px-4 shadow-hairline shrink-0",
		review ? "py-3" : "h-bar justify-center",
	]}
>
	<div class="flex flex-wrap items-center gap-2 min-w-0">
		<div class="title flex items-center gap-2 min-w-0">
			{#if review}
				<ReviewName {repoPath} {review} />
				<Badge tooltip="Copy review ID" onclick={() => copyText(review.id)}
					>{review.id}</Badge
				>
				{#if holdsThreads}
					<StatePill review={review.state} />
				{/if}
			{/if}
		</div>
		<div class="flex flex-wrap items-center gap-2 ml-auto">
			{@render actions()}
		</div>
	</div>
	{#if review}
		<div
			class="flex flex-wrap items-center gap-2 min-w-0 text-small text-text-subtle"
		>
			{@render standing(review)}
			{#if hasThreads}
				{@render dot()}
				<ReviewStateTally {threads} />
				<ReviewThreadFilter {threads} bind:this={filter} />
			{/if}
		</div>
	{/if}
</header>

<style>
.title {
	flex: 1 1 var(--review-title-min);
}
</style>
