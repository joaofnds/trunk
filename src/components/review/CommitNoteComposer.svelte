<script lang="ts">
import GitCommitHorizontal from "@lucide/svelte/icons/git-commit-horizontal";
import { copyText } from "../../lib/clipboard.js";
import type { CommitNote } from "../../lib/repo/commit-note.svelte.js";
import { holdsBatch } from "../../lib/review/batch.js";
import type { ReviewComments } from "../../lib/review/review-comments.svelte.js";
import ComposerFrame from "./ComposerFrame.svelte";

interface Props {
	note: CommitNote;
	commit: string;
	reviewComments: ReviewComments;
}

const { note, commit, reviewComments }: Props = $props();

const draft = $derived(note.session.draft);
</script>

<ComposerFrame
	activeReview={reviewComments.activeReview}
	activeReviewId={reviewComments.activeReviewId}
	oncopyreviewid={copyText}
	placeholder="Whole-commit note… Markdown supported"
	bind:text={draft.text}
	busy={draft.saving}
	batchHeld={holdsBatch(reviewComments.activeReview)}
	submitLabel="Add note"
	submitDisabled={!draft.savable}
	onsubmit={(delivery) => void note.save(delivery)}
	oncancel={() => note.cancel()}
	onescape={() => note.cancel()}
>
	{#snippet heading()}
		<GitCommitHorizontal
			size={12}
			class="shrink-0 text-accent"
			aria-hidden="true"
		/>
		Note on {commit}
	{/snippet}
</ComposerFrame>
