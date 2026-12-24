<script lang="ts">
import EyeOff from "@lucide/svelte/icons/eye-off";
import StepBack from "@lucide/svelte/icons/step-back";
import { fromAction } from "svelte/attachments";
import { retryOffer } from "../../lib/history/blame-options.js";
import {
	creditDetail,
	creditLabel,
	type LineAuthor,
	refusalDetail,
	refusalLabel,
} from "../../lib/history/line-author.js";
import type { CreditAnswer } from "../../lib/history/line-credit.svelte.js";
import { getMinuteClock } from "../../lib/minute-clock.svelte.js";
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

const clock = getMinuteClock();

const ACTIONS = "inline-flex min-w-0 items-center gap-1";
</script>

{#if answer.status === "ready"}
	{@const change = answer.change}
	{#if change.commit === null}
		<span class="min-w-0 truncate text-text-muted"
			>{creditLabel(change, clock.minute)}</span
		>
	{:else}
		{@const detail = creditDetail(change)}
		<span class={ACTIONS}>
			{#if change.credit === "passed_over_ignored"}
				<EyeOff size={12} aria-hidden="true" class="shrink-0 text-text-muted" />
			{/if}
			<LinkButton
				tone="muted"
				truncate
				aria-label="Show where this line last changed. {detail.replaceAll(
					"\n",
					". ",
				)}"
				onclick={() => onopen(change)}
				{@attach fromAction(tooltip, () => detail)}
				>{creditLabel(change, clock.minute)}</LinkButton
			>
			{#if onbefore && change.before !== null}
				<RowAction
					tone="muted"
					size="compact"
					aria-label="Show the file before this change"
					onclick={() => onbefore(change)}
					{@attach fromAction(tooltip, () => "Before this change")}
					><StepBack size={12} aria-hidden="true" /></RowAction
				>
			{/if}
		</span>
	{/if}
{:else if answer.status === "refused"}
	<span
		class="min-w-0 truncate text-text-muted"
		{@attach fromAction(tooltip, () => refusalDetail(answer.reason))}
		>{refusalLabel(answer.reason)}</span
	>
{:else if answer.status === "failed"}
	{@const offer = retryOffer(answer.listRefused)}
	<LinkButton
		tone="muted"
		truncate
		aria-label="Could not read who last changed this line: {answer.message}. {offer.action}."
		onclick={onretry}
		{@attach fromAction(tooltip, () => `${answer.message}\n${offer.hint}`)}
		>{answer.listRefused
			? "Ignore list unreadable"
			: "Author unknown"}</LinkButton
	>
{/if}
