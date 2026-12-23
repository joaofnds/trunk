<script lang="ts">
import Send from "@lucide/svelte/icons/send";
import type { Review } from "../../lib/command-replies.js";
import { plural } from "../../lib/plural.js";
import { sendReview } from "../../lib/review/review-actions.js";
import Button from "../../lib/ui/Button.svelte";
import Dialog from "../../lib/ui/Dialog.svelte";

interface Props {
	repoPath: string;
	/** A review with comments held for the agent. */
	review: Review;
	/** Whether a filter keeps some of its threads off the page, which are sent
	 *  all the same. */
	filtered: boolean;
}

const { repoPath, review, filtered }: Props = $props();

let asking = $state(false);
let anchor = $state<HTMLElement>();

const count = $derived(review.pending_count);
// An archived review stays unseen after its batch is sent.
const when = $derived(review.archived ? " once the review is unarchived" : "");

function cancel() {
	asking = false;
}

function send() {
	asking = false;
	void sendReview(repoPath, review.id);
}

function dismiss({ target }: PointerEvent) {
	if (!(target instanceof Node && anchor?.contains(target))) asking = false;
}
</script>

<svelte:window onpointerdown={dismiss} />

<div class="relative" bind:this={anchor}>
	<Button
		size="base"
		variant="primary"
		title="Send all held comments in this review to the agent"
		onclick={() => {
			asking = !asking;
		}}
	>
		<Send size={12} />
		<span>{`${filtered ? "Send all" : "Send"} ${count}`}</span>
	</Button>
	{#if asking}
		<div class="popover">
			<Dialog
				variant="anchored"
				title="Send {review.id}?"
				onkeydown={({ key }) => {
					if (key === "Escape") cancel();
				}}
			>
				<p class="m-0 text-callout leading-normal text-text-muted"
					>The agent will be able to read and reply to
					{plural(count, "held comment")}{when}. Nothing is deleted.</p
				>
				<div class="flex justify-end gap-2">
					<Button size="base" variant="ghost" onclick={cancel}>Cancel</Button>
					<Button size="base" variant="primary" onclick={send}>Send</Button>
				</div>
			</Dialog>
		</div>
	{/if}
</div>

<style>
/* Under its button and aligned to its trailing edge. */
.popover {
	position: absolute;
	top: 100%;
	right: 0;
	z-index: 10;
	width: calc(80 * var(--u));
	margin-top: var(--space-1);
}
</style>
