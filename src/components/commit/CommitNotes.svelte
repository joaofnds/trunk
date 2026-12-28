<script lang="ts">
import GitCommitHorizontal from "@lucide/svelte/icons/git-commit-horizontal";
import MessageSquarePlus from "@lucide/svelte/icons/message-square-plus";
import type { Delivery } from "../../lib/command-arguments.js";
import { notesOnCommit } from "../../lib/review/comment-matching.js";
import type { CommitReview } from "../../lib/review/commit-review.js";
import { addCommitThread } from "../../lib/review/review-comment-actions.js";
import {
	filterThreads,
	threadMatchesFilter,
} from "../../lib/review/review-filter.js";
import { ThreadFolds } from "../../lib/review/thread-folds.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import PaneBar from "../../lib/ui/PaneBar.svelte";
import ComposerFrame from "../review/ComposerFrame.svelte";
import InlineThread from "../review/InlineThread.svelte";

interface Props {
	repoPath: string;
	commitOid: string;
	review: CommitReview;
}

const { repoPath, commitOid, review }: Props = $props();

const folds = new ThreadFolds();
const filter = $derived(review.filter);
const notes = $derived(notesOnCommit(review.comments.threads, commitOid));
const visibleNotes = $derived(filterThreads(notes, filter));
const draft = $derived(review.commitNoteDraft(commitOid));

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
	style:display={filter === "none" ? "none" : "flex"}
	aria-hidden={filter === "none"}
>
	<PaneBar>
		<span class="text-callout font-semibold text-text">
			Notes{#if visibleNotes.length > 0}
				({visibleNotes.length})
			{/if}
		</span>
		{#snippet actions()}
			{#if !draft.editing && filter !== "none"}
				<Button size="sm" variant="ghost" onclick={openAddNote}>
					<MessageSquarePlus />
					<span>Add Note</span>
				</Button>
			{/if}
		{/snippet}
	</PaneBar>

	{#if draft.editing}
		<div
			data-testid="note-composer"
			class="flex flex-col pb-2 px-3"
			style:display={filter === "none" ? "none" : "flex"}
		>
			<ComposerFrame
				activeReview={review.comments.activeReview}
				placeholder="Leave a note on this commit…"
				{draft}
				submitLabel="Add Note"
				onsubmit={(delivery) => void saveNote(delivery)}
				oncancel={cancelAddNote}
				escapeKey="cancels"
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
		<ul class="flex flex-col gap-1 pb-2 px-3">
			{#each notes as comment (comment.id)}
				<li
					style:display={filter !== "none" &&
					threadMatchesFilter(comment, filter)
						? "list-item"
						: "none"}
				>
					<InlineThread
						thread={comment}
						{repoPath}
						editor={review.commitNoteEditor(comment)}
						{folds}
						virtualized={false}
						split={false}
					/>
				</li>
			{/each}
		</ul>
	{/if}
</div>
