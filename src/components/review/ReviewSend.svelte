<script lang="ts">
import Send from "@lucide/svelte/icons/send";
import type { Review } from "../../lib/command-replies.js";
import { plural } from "../../lib/plural.js";
import { sendReview } from "../../lib/review/review-actions.js";
import Button from "../../lib/ui/Button.svelte";
import CancelConfirm from "../../lib/ui/CancelConfirm.svelte";
import Dialog from "../../lib/ui/Dialog.svelte";
import { dismissible } from "../../lib/ui/dismissible.js";

interface Props {
	repoPath: string;
	review: Review;
	filtered: boolean;
}

const { repoPath, review, filtered }: Props = $props();

let asking = $state(false);
let question = $state<HTMLElement>();
let opener = $state<HTMLElement>();

const count = $derived(review.pending_count);
const when = $derived(review.archived ? " once the review is unarchived" : "");

function cancel() {
	if (question?.contains(document.activeElement)) {
		opener?.querySelector("button")?.focus();
	}
	asking = false;
}

function send() {
	asking = false;
	void sendReview(repoPath, review.id);
}
</script>

<div
	class="relative"
	bind:this={opener}
	{@attach asking && dismissible(cancel)}
>
	<Button
		size="base"
		variant="primary"
		tooltip="Send all held comments in this review to the agent"
		onclick={() => {
			asking = !asking;
		}}
	>
		<Send />
		<span>{`${filtered ? "Send all" : "Send"} ${count}`}</span>
	</Button>
	{#if asking}
		<div class="popover" bind:this={question}>
			<Dialog variant="anchored" title="Send {review.id}?">
				<p class="text-callout leading-normal text-text-muted"
					>The agent will be able to read and reply to
					{plural(count, "held comment")}{when}. Nothing is deleted.</p
				>

				{#snippet actions()}
					<CancelConfirm
						size="sm"
						cancel={{ onclick: cancel }}
						confirm={{ label: "Send", onclick: send }}
					/>
				{/snippet}
			</Dialog>
		</div>
	{/if}
</div>

<style>
.popover {
	position: absolute;
	top: 100%;
	right: 0;
	z-index: var(--layer-pane);
	width: calc(80 * var(--u));
	margin-top: var(--space-1);
}
</style>
