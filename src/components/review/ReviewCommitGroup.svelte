<script lang="ts">
import MessageSquareText from "@lucide/svelte/icons/message-square-text";
import type { Snippet } from "svelte";
import { copySha } from "../../lib/clipboard.js";
import type { SessionCommit, Thread } from "../../lib/command-replies.js";
import { getMinuteClock } from "../../lib/minute-clock.svelte.js";
import { plural } from "../../lib/plural.js";
import { exactLabel, relativeLabel } from "../../lib/relative-time.js";
import type { CommitNote } from "../../lib/repo/commit-note.svelte.js";
import type { ReviewComments } from "../../lib/review/review-comments.svelte.js";
import type {
	ReviewFile,
	ReviewGroup,
} from "../../lib/review/review-sections.js";
import type { ShownThreads } from "../../lib/review/shown-threads.svelte.js";
import Badge from "../../lib/ui/Badge.svelte";
import Button from "../../lib/ui/Button.svelte";
import LinkButton from "../../lib/ui/LinkButton.svelte";
import CommitNoteComposer from "./CommitNoteComposer.svelte";
import FoldBar from "./FoldBar.svelte";
import ReviewFileThreads from "./ReviewFileThreads.svelte";
import ReviewMeta from "./ReviewMeta.svelte";

interface Props {
	group: ReviewGroup;
	threads: ShownThreads;
	note: CommitNote;
	reviewComments: ReviewComments;
	card: Snippet<[Thread]>;
	onopencommit: (oid: string) => void;
	onopenfile: (group: ReviewGroup, file: ReviewFile) => void;
}

const {
	group,
	threads,
	note,
	reviewComments,
	card,
	onopencommit,
	onopenfile,
}: Props = $props();

const clock = getMinuteClock();

const FOLD_NOUNS: Record<ReviewGroup["kind"], string> = {
	commit: "commit",
	gone: "commit",
	uncommitted: "uncommitted changes",
	current: "current file content",
};

const folded = $derived(threads.isGroupFolded(group));
const label = $derived.by(() => {
	if (group.kind === "current") return "Current file content";
	if (group.kind === "uncommitted") return "Uncommitted changes";
	return `Commit ${group.commit?.short_oid}`;
});
</script>

{#snippet node()}
	<span class="inline-flex w-control-xs shrink-0 justify-center"
		><span class="node" data-kind={group.kind}></span></span
	>
{/snippet}

{#snippet commitName(commit: SessionCommit)}
	<span class="pointer-events-auto flex">
		<Badge title="Copy SHA" onclick={() => copySha(commit.oid)}
			>{commit.short_oid}</Badge
		>
	</span>
	<span
		class="pointer-events-auto min-w-0 shrink text-body font-medium text-text-strong"
	>
		<LinkButton
			truncate
			aria-label="Jump to commit {commit.short_oid}"
			onclick={() => onopencommit(commit.oid)}
			>{commit.summary}</LinkButton
		>
	</span>
	{#if commit.author_timestamp !== null}
		<span class="pointer-events-auto flex">
			<ReviewMeta title={exactLabel(commit.author_timestamp)}
				>{relativeLabel(commit.author_timestamp, {
					nowMinute: clock.minute,
				})}</ReviewMeta
			>
		</span>
	{/if}
{/snippet}

{#snippet name()}
	{#if group.kind === "commit" && group.commit}
		{@render commitName(group.commit)}
	{:else if group.kind === "gone" && group.commit}
		<Badge variant="label">{group.commit.short_oid}</Badge>
		<span class="min-w-0 truncate text-text-subtle"
			>{group.commit.summary} · commit no longer exists</span
		>
	{:else}
		<span class="text-body font-medium text-text-strong"
			>{group.kind === "uncommitted"
				? "Uncommitted changes"
				: "Current file content · HEAD"}</span
		>
	{/if}
{/snippet}

<li
	aria-label={label}
	style:display={threads.hides(group.threads) ? "none" : "block"}
>
	<div class="review-group-head flex h-bar bg-surface text-callout text-text">
		<FoldBar
			noun={FOLD_NOUNS[group.kind]}
			inset="group"
			collapsed={folded}
			ontoggle={() => threads.toggleGroup(group)}
			lead={node}
		>
			{@render name()}
			<span class="flex-1"></span>
			{#if group.kind === "commit" && group.commit}
				{@const oid = group.commit.oid}
				<span class="pointer-events-auto flex">
					<Button
						size="sm"
						variant="ghost"
						onclick={() => note.open(oid)}
						disabled={note.session.draft.sending !== null}
					>
						<MessageSquareText size={12} />
						<span>Add note</span>
					</Button>
				</span>
			{/if}
			<ReviewMeta>{plural(threads.count(group.threads), "thread")}</ReviewMeta>
		</FoldBar>
	</div>

	<div
		class="list flex flex-col gap-2"
		style:display={folded ? "none" : "flex"}
	>
		{#if group.commit && note.isOn(group.commit.oid)}
			<div class="flex">
				<CommitNoteComposer
					{note}
					commit={group.commit.short_oid}
					{reviewComments}
				/>
			</div>
		{/if}

		{#if group.threads.length === 0}
			<span class="flex h-bar items-center text-text-muted text-small">
				No comments on this commit.
			</span>
		{/if}

		{#if group.notes.length > 0}
			<ul class="flex flex-col gap-2 list-none m-0 p-0">
				{#each group.notes as thread (thread.id)}
					<li style:display={threads.shows(thread) ? "list-item" : "none"}>
						{@render card(thread)}
					</li>
				{/each}
			</ul>
		{/if}

		{#each group.files as file (file.path)}
			<ReviewFileThreads
				{group}
				{file}
				{threads}
				{card}
				onopen={() => onopenfile(group, file)}
			/>
		{/each}
	</div>
</li>

<style>
/* Under its branch's bar, which stays in view above it. */
.review-group-head {
	position: sticky;
	top: var(--bar-h);
	z-index: 3;
	box-shadow: var(--shadow-hairline);
}
.node {
	flex-shrink: 0;
	width: calc(5 * var(--u) / 2);
	height: calc(5 * var(--u) / 2);
	border-radius: 50%;
	background: var(--lane);
}
.node[data-kind="uncommitted"],
.node[data-kind="current"] {
	background: var(--color-surface);
	border: 1px dashed var(--lane);
}
.node[data-kind="gone"] {
	background: var(--color-surface);
	border: 1px dashed var(--color-text-subtle);
}
/* A commit's files and cards start under its chevron, past the slot that holds
   its dot, and the commit ends in its own hairline 16px under them. A file's
   bar sits right under the commit's, and anything else 8px under it. */
.list {
	padding: 0 var(--space-4) var(--space-4)
		calc(var(--space-4) + var(--control-xs-h) + var(--space-2));
	box-shadow: var(--shadow-hairline);
}
.list > :global(:first-child:not([data-review-file])) {
	margin-top: var(--space-2);
}
</style>
