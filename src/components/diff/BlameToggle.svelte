<script lang="ts">
import UsersRound from "@lucide/svelte/icons/users-round";
import { fromAction } from "svelte/attachments";
import type { BlameColumn } from "../../lib/history/blame-column.svelte.js";
import { retryOffer } from "../../lib/history/blame-options.js";
import { tooltip } from "../../lib/tooltip.js";
import Button from "../../lib/ui/Button.svelte";
import LinkButton from "../../lib/ui/LinkButton.svelte";

interface Props {
	column: Pick<BlameColumn, "file" | "status">;
	onchange: (open: boolean) => void;
	onretry: () => void;
}

let { column, onchange, onretry }: Props = $props();

const open = $derived(column.file !== null);
</script>

<Button
	icon
	size="sm"
	variant="ghost"
	aria-label="Show who last changed each line"
	aria-pressed={open}
	busy={column.status.kind === "loading"}
	tooltip="Show who last changed each line"
	onclick={() => onchange(!open)}
>
	<UsersRound size={14} aria-hidden="true" />
</Button>
{#if column.status.kind === "failed"}
	{@const failure = column.status}
	{@const offer = retryOffer(failure.listRefused)}
	<LinkButton
		tone="muted"
		aria-label="Could not read who last changed these lines: {failure.message}. {offer.action}."
		onclick={onretry}
		{@attach fromAction(tooltip, () => `${failure.message}\n${offer.hint}`)}
		>{failure.listRefused
			? "Ignore list unreadable"
			: "Authors unknown"}</LinkButton
	>
{/if}
