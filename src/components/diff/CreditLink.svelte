<script lang="ts">
import { fromAction } from "svelte/attachments";
import {
	creditDetail,
	creditLabel,
	type LineAuthor,
} from "../../lib/line-author.js";
import type { CreditAnswer } from "../../lib/line-credit.svelte.js";
import { currentMinute } from "../../lib/now.svelte.js";
import { tooltip } from "../../lib/tooltip.js";
import LinkButton from "../../lib/ui/LinkButton.svelte";

interface Props {
	answer: CreditAnswer;
	onopen: (author: LineAuthor) => void;
	onretry: () => void;
}

let { answer, onopen, onretry }: Props = $props();
</script>

{#if answer.status === "ready"}
	{@const author = answer.author}
	{@const detail = creditDetail(author)}
	<LinkButton
		tone="muted"
		truncate
		aria-label="Open the commit that last changed this line. {detail.replaceAll(
			"\n",
			". ",
		)}"
		onclick={() => onopen(author)}
		{@attach fromAction(tooltip, () => detail)}
		>{creditLabel(author, currentMinute())}</LinkButton
	>
{:else if answer.status === "failed"}
	<LinkButton
		tone="muted"
		truncate
		aria-label="Could not read who last changed this line: {answer.message}. Try again."
		onclick={onretry}
		{@attach fromAction(
			tooltip,
			() => `${answer.message}\nClick to try again.`,
		)}
		>Author unknown</LinkButton
	>
{/if}
