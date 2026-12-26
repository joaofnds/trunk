<script lang="ts">
import GitCommitHorizontal from "@lucide/svelte/icons/git-commit-horizontal";
import type { CommitNote } from "../../lib/repo/commit-note.svelte.js";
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
	placeholder="Whole-commit note… Markdown supported"
	{draft}
	submitLabel="Add note"
	onsubmit={(delivery) => void note.save(delivery)}
	oncancel={() => note.cancel()}
	escapeKey="cancels"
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
