<script lang="ts">
import type { Review } from "../../lib/command-replies.js";
import { ReviewRenaming } from "../../lib/review/review-renaming.svelte.js";
import { reviewTitle } from "../../lib/review/review-title.js";
import { selectOnOpen } from "../../lib/review/select-on-open.js";
import LinkButton from "../../lib/ui/LinkButton.svelte";
import TextField from "../../lib/ui/TextField.svelte";
import ReviewTitle from "./ReviewTitle.svelte";

const { repoPath, review }: { repoPath: string; review: Review } = $props();

const renaming = new ReviewRenaming(() => repoPath);
</script>

{#if renaming.holds(review)}
	<div class="field">
		<TextField
			variant="title"
			bind:value={renaming.typed}
			onblur={renaming.commit}
			onkeydown={renaming.press}
			aria-label="Review title"
			{@attach selectOnOpen}
		/>
	</div>
{:else}
	<h1 class="min-w-0 truncate text-title font-semibold text-text-strong">
		<LinkButton
			truncate
			tooltip="Click to rename"
			onclick={() => renaming.open(review)}
			><ReviewTitle title={reviewTitle(review)} /></LinkButton
		>
	</h1>
{/if}

<style>
.field {
	width: calc(70 * var(--u));
}
</style>
