<script lang="ts">
import { tick } from "svelte";
import type { ReplyId, Thread } from "../../lib/command-replies.js";
import type { ThreadEditorSession } from "../../lib/review/review-editors.svelte.js";
import { reviewVisibility } from "../../lib/review/review-visibility.svelte.js";
import {
	earlierEntries,
	threadTimeline,
} from "../../lib/review/thread-timeline.js";
import { isUnseenAgentReply } from "../../lib/review/unread.js";
import Row from "../../lib/ui/Row.svelte";
import MessageAvatar from "./MessageAvatar.svelte";
import ThreadEvent from "./ThreadEvent.svelte";
import ThreadFollowEvent from "./ThreadFollowEvent.svelte";
import ThreadReply from "./ThreadReply.svelte";

interface Props {
	thread: Thread;
	repoPath: string;
	editor: ThreadEditorSession;
	searchQuery: string;
	virtualized: boolean;
	ondelete: (id: ReplyId) => void;
}

const { thread, repoPath, editor, searchQuery, virtualized, ondelete }: Props =
	$props();

const visibility = reviewVisibility();
const timelineId = $props.id();

const timeline = $derived(
	threadTimeline(thread.replies, thread.history, thread.follows),
);
const earlier = $derived(earlierEntries(timeline));
const editingEarlierReply = $derived(
	earlier.some(
		(entry) => entry.kind === "reply" && entry.key === editor.editingReplyId,
	),
);
let expanded = $derived(
	Boolean(
		searchQuery &&
			earlier.some(
				(entry) =>
					entry.kind === "reply" &&
					entry.reply.text.toLowerCase().includes(searchQuery),
			),
	) ||
		editingEarlierReply ||
		editor.repliesExpanded,
);

function setExpanded(value: boolean) {
	if (searchQuery) expanded = value;
	else editor.repliesExpanded = value;
}
const visibleEntries = $derived(
	expanded ? timeline : timeline.slice(earlier.length),
);
const earlierAuthors = $derived(
	Array.from(
		new Set(
			earlier.flatMap((entry) =>
				entry.kind === "reply" ? [entry.reply.channel] : [],
			),
		),
	),
);
const disclosureLabel = $derived.by(() => {
	const repliesOnly = earlier.every((entry) => entry.kind === "reply");
	if (expanded) {
		return repliesOnly ? "Hide earlier replies" : "Hide earlier activity";
	}

	return repliesOnly
		? `Show ${earlier.length} earlier replies`
		: `Show earlier activity (${earlier.length})`;
});

let list: HTMLUListElement | undefined = $state();
let earlierHistoryExceedsViewport = $state(false);

$effect(() => {
	const timelineList = list;
	const count = earlier.length;
	const recent = timelineList?.children.item(count);
	const viewport = timelineList?.closest<HTMLElement>("[data-thread-scroll]");
	if (!expanded || count === 0 || !timelineList || !recent || !viewport) {
		earlierHistoryExceedsViewport = false;
		return;
	}

	const measure = () => {
		const height =
			recent.getBoundingClientRect().top -
			timelineList.getBoundingClientRect().top;
		earlierHistoryExceedsViewport =
			viewport.clientHeight > 0 && height > viewport.clientHeight;
	};

	measure();
	const observer = new ResizeObserver(measure);
	observer.observe(timelineList);
	observer.observe(viewport);

	return () => observer.disconnect();
});

function toggleHistory(control: HTMLButtonElement) {
	if (editingEarlierReply) return;

	control.focus({ preventScroll: true });
	setExpanded(!expanded);
}

async function backToRecent() {
	setExpanded(false);
	await tick();

	const firstRecent = list?.firstElementChild;
	if (firstRecent instanceof HTMLElement) {
		firstRecent.focus({ preventScroll: virtualized });
	}
}
</script>

{#if timeline.length > 0}
	{#if earlier.length > 0}
		<div class="thread-replies-more bg-surface shadow-hairline-top">
			<Row
				variant="flush"
				tone="muted"
				aria-expanded={expanded}
				aria-controls={timelineId}
				aria-disabled={editingEarlierReply || undefined}
				onclick={(event) => toggleHistory(event.currentTarget)}
			>
				<span class="thread-replies-faces flex pl-1" aria-hidden="true">
					{#each earlierAuthors as channel (channel)}
						<MessageAvatar {channel} size="sm" />
					{/each}
				</span>
				<span class="text-small font-medium">{disclosureLabel}</span>
			</Row>
		</div>
	{/if}
	<ul id={timelineId} bind:this={list} class="flex flex-col">
		{#each visibleEntries as entry (entry.key)}
			<li
				class="thread-reply shadow-hairline-top"
				data-thread-entry={entry.key}
				tabindex="-1"
				{@attach entry.kind === "reply" && isUnseenAgentReply(entry.reply)
					? visibility?.replies.watch(entry.reply.id)
					: undefined}
			>
				{#if entry.kind === "change"}
					<ThreadEvent change={entry.change} />
				{:else if entry.kind === "follow"}
					<ThreadFollowEvent follow={entry.follow} />
				{:else}
					<ThreadReply
						reply={entry.reply}
						{repoPath}
						{editor}
						dimmed={thread.state === "dismissed"}
						{virtualized}
						ondelete={() => ondelete(entry.reply.id)}
					/>
				{/if}
			</li>
		{/each}
	</ul>
{/if}

{#if expanded && !editingEarlierReply && earlierHistoryExceedsViewport}
	<div class="thread-replies-more bg-surface shadow-hairline-top">
		<Row variant="flush" tone="muted" onclick={backToRecent}>
			<span class="text-small font-medium">
				{thread.replies.length > 0
					? "Back to recent replies"
					: "Back to recent activity"}
			</span>
		</Row>
	</div>
{/if}

<style>
.thread-replies-faces > :global(* + *) {
	margin-left: calc(-1 * var(--u));
}
.thread-replies-faces > :global(*) {
	box-shadow: 0 0 0 2px var(--color-surface);
}
.thread-replies-more:has(:global(:focus-visible)),
.thread-reply:focus-visible {
	box-shadow: inset 0 0 0 2px var(--color-accent);
}
</style>
