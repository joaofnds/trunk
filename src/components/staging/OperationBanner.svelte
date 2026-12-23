<script lang="ts">
import GitBranch from "@lucide/svelte/icons/git-branch";
import GitMerge from "@lucide/svelte/icons/git-merge";
import type { OperationInfo } from "../../lib/command-replies.js";
import type { StoppedOperation } from "../../lib/repo/stopped-operation.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import BranchChip from "../BranchChip.svelte";
import CommitChip from "../CommitChip.svelte";

interface Props {
	/** The merge, cherry-pick or revert under way. */
	operation: OperationInfo;
	stopped: StoppedOperation;
	/** Whether no file is left in conflict, which Continue waits for. */
	resolved: boolean;
}

const { operation, stopped, resolved }: Props = $props();

const merging = $derived(operation.op_type === "Merge");
/** What is applied one commit at a time, and so continued from here. A merge
 *  is committed from the panel's foot. */
const picking = $derived(
	operation.op_type === "CherryPick" || operation.op_type === "Revert"
		? operation.op_type
		: null,
);
</script>

<div
	class="shrink-0 min-h-banded-lg py-1 px-3 flex items-center gap-2 shadow-hairline"
	style:background={merging
		? "var(--color-banner-warning-bg)"
		: "var(--color-banner-info-bg)"}
>
	<span
		class="inline-flex items-center shrink-0"
		style:color={merging
			? "var(--color-banner-warning-border)"
			: "var(--color-banner-info-border)"}
	>
		{#if merging}
			<GitMerge size={14} />
		{:else}
			<GitBranch size={14} />
		{/if}
	</span>
	<div
		class="text-callout text-text flex-1 overflow-hidden flex items-center gap-1 whitespace-nowrap"
	>
		{#if merging}
			<span class="shrink-0">Merging</span>
			{#if operation.source_branch !== null}
				<BranchChip name={operation.source_branch} />
			{/if}
			{#if operation.target_branch !== null}
				<span class="shrink-0">into</span>
				<BranchChip name={operation.target_branch} />
			{/if}
		{:else}
			<span class="shrink-0"
				>{picking === "CherryPick" ? "Cherry-picking" : "Reverting"}</span
			>
			{#if operation.commit !== null}
				<CommitChip oid={operation.commit.oid} />
				<span class="truncate min-w-0">{operation.commit.summary}</span>
			{/if}
		{/if}
	</div>
	{#if picking !== null}
		<div class="flex gap-1 shrink-0">
			<Button
				size="sm"
				variant="success"
				onclick={() => stopped.continuePick(picking)}
				busy={stopped.isRunning("continue")}
				disabled={!resolved || stopped.isHeld("continue")}
				>Continue</Button
			>
			<Button
				size="sm"
				variant="danger"
				onclick={() => stopped.abort(picking)}
				busy={stopped.isRunning("abort")}
				disabled={stopped.isHeld("abort")}
				>Abort</Button
			>
		</div>
	{/if}
</div>
