<script lang="ts">
import GitCommitHorizontal from "@lucide/svelte/icons/git-commit-horizontal";
import MessageSquarePlus from "@lucide/svelte/icons/message-square-plus";
import { copyText } from "../../lib/clipboard.js";
import type { Delivery } from "../../lib/command-arguments.js";
import type { ReviewId, Thread } from "../../lib/command-replies.js";
import type { DraftText } from "../../lib/draft-text.svelte.js";
import {
	addCommitThread,
	deleteThread,
	editThread,
} from "../../lib/review/review-comment-actions.js";
import type { ThreadEditorSession } from "../../lib/review/review-editors.svelte.js";
import {
	filterThreads,
	type ReviewFilter,
	threadMatchesFilter,
} from "../../lib/review/review-filter.js";
import Button from "../../lib/ui/Button.svelte";
import ComposerFrame from "../review/ComposerFrame.svelte";
import ThreadCard from "../review/ThreadCard.svelte";

interface Props {
	notes: readonly Thread[];
	repoPath: string;
	commitOid: string;
	reviewFilter: ReviewFilter;
	activeReviewId: ReviewId | null;
	batchHeld: boolean;
	editorSessionForThread: (thread: Thread) => ThreadEditorSession;
	editorDraftFor: (
		reviewId: ReviewId | null,
		labels: { readonly surface: string; readonly target: string },
	) => DraftText;
}

let {
	notes,
	repoPath,
	commitOid,
	reviewFilter,
	activeReviewId,
	batchHeld,
	editorSessionForThread,
	editorDraftFor,
}: Props = $props();

const visibleNotes = $derived(filterThreads(notes, reviewFilter));

const draft = $derived(
	editorDraftFor(activeReviewId, {
		surface: "commit-note",
		target: commitOid,
	}),
);

function openAddNote() {
	if (!draft.editing) draft.open();
}

function cancelAddNote() {
	draft.close();
}

async function saveNote(delivery: Delivery) {
	const oid = commitOid;
	await draft.save(delivery, (text) =>
		addCommitThread(repoPath, { commitOid: oid, text }, delivery),
	);
}
</script>

<div
	data-testid="commit-notes"
	class="flex flex-col"
	style:display={reviewFilter === "none" ? "none" : "flex"}
	aria-hidden={reviewFilter === "none"}
>
	<div class="flex h-bar shrink-0 items-center gap-2 px-3 shadow-hairline">
		<span class="flex-1 text-callout font-semibold text-text">
			Notes{#if visibleNotes.length > 0}
				({visibleNotes.length})
			{/if}
		</span>
		{#if !draft.editing && reviewFilter !== "none"}
			<Button size="sm" variant="ghost" onclick={openAddNote}>
				<MessageSquarePlus size={14} />
				<span>Add note</span>
			</Button>
		{/if}
	</div>

	{#if draft.editing}
		<div
			data-testid="note-composer"
			class="flex flex-col pb-2 px-3"
			style:display={reviewFilter === "none" ? "none" : "flex"}
		>
			<ComposerFrame
				activeReview={null}
				{activeReviewId}
				oncopyreviewid={copyText}
				placeholder="Leave a note on this commit…"
				bind:text={draft.text}
				busy={draft.saving}
				{batchHeld}
				submitLabel="Add note"
				submitDisabled={!draft.savable}
				onsubmit={(delivery) => void saveNote(delivery)}
				oncancel={cancelAddNote}
				onescape={cancelAddNote}
			>
				{#snippet heading()}
					<GitCommitHorizontal
						size={12}
						class="shrink-0 text-accent"
						aria-hidden="true"
					/>
					Note on this commit
				{/snippet}
			</ComposerFrame>
		</div>
	{/if}

	{#if notes.length > 0}
		<ul class="flex flex-col gap-1 list-none m-0 pb-2 px-3">
			{#each notes as comment (comment.id)}
				<li
					style:display={reviewFilter !== "none" &&
					threadMatchesFilter(comment, reviewFilter)
						? "list-item"
						: "none"}
				>
					<ThreadCard
						thread={comment}
						{repoPath}
						variant="inline"
						confirmDelete={false}
						onedit={(id, text) => editThread(repoPath, id, text)}
						ondelete={(id) => deleteThread(repoPath, id)}
						{editorSessionForThread}
					/>
				</li>
			{/each}
		</ul>
	{/if}
</div>
