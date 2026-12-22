<script lang="ts">
import GitCommitHorizontal from "@lucide/svelte/icons/git-commit-horizontal";
import { copyText } from "../../lib/clipboard.js";
import type { CommitNote } from "../../lib/commit-note.svelte.js";
import type { ReviewCommentsManager } from "../../lib/review-comments.svelte.js";
import ComposerFrame from "./ComposerFrame.svelte";

interface Props {
	note: CommitNote;
	/** The commit the note is on, as the user reads it. */
	commit: string;
	reviewComments: ReviewCommentsManager;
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
	busy={note.session.busy}
	submitLabel={note.joinsBatch ? "Add to batch" : "Add note"}
	submitDisabled={!draft.valid || note.session.saving}
	onsubmit={() => void note.submit()}
	onhold={note.joinsBatch ? undefined : () => void note.hold()}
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
