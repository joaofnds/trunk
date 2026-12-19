<script lang="ts">
import StepBack from "@lucide/svelte/icons/step-back";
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
import RowAction from "../../lib/ui/RowAction.svelte";

interface Props {
	answer: CreditAnswer;
	onopen: (author: LineAuthor) => void;
	/** Shows the file as it stood just before the credited change. Without it
	 *  the credit offers no way there. */
	onbefore?: (author: LineAuthor) => void;
	onretry: () => void;
}

let { answer, onopen, onbefore, onretry }: Props = $props();

const ACTIONS = "inline-flex min-w-0 items-center gap-1";
</script>

{#if answer.status === "ready"}
	{@const author = answer.author}
	{@const detail = creditDetail(author)}
	<span class={ACTIONS}>
		<LinkButton
			tone="muted"
			truncate
			aria-label="Show where this line last changed. {detail.replaceAll(
				"\n",
				". ",
			)}"
			onclick={() => onopen(author)}
			{@attach fromAction(tooltip, () => detail)}
			>{creditLabel(author, currentMinute())}</LinkButton
		>
		{#if onbefore && author.before !== null}
			<RowAction
				tone="muted"
				size="compact"
				aria-label="Show the file before this change"
				onclick={() => onbefore(author)}
				{@attach fromAction(tooltip, () => "Before this change")}
				><StepBack size={12} aria-hidden="true" /></RowAction
			>
		{/if}
	</span>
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
