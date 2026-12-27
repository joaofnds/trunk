<script lang="ts">
import GitBranch from "@lucide/svelte/icons/git-branch";
import GitMerge from "@lucide/svelte/icons/git-merge";
import type { Operation } from "../../lib/command-replies.js";
import type {
	OperationInATerminal,
	StoppedOperation,
} from "../../lib/repo/stopped-operation.svelte.js";
import Banner from "../../lib/ui/Banner.svelte";
import Button from "../../lib/ui/Button.svelte";
import BranchChip from "../BranchChip.svelte";
import CommitChip from "../CommitChip.svelte";

interface Props {
	operation: Exclude<Operation, { readonly kind: "rebase" }>;
	stopped: StoppedOperation;
	resolved: boolean;
}

const { operation, stopped, resolved }: Props = $props();

const IN_A_TERMINAL: Record<OperationInATerminal, string> = {
	bisect: "Bisecting in your terminal",
	apply_mailbox: "Applying patches in your terminal",
};

const merging = $derived(operation.kind === "merge");
const picking = $derived(
	operation.kind === "cherry_pick" || operation.kind === "revert"
		? operation.kind
		: null,
);
</script>

<Banner tone={merging ? "warning" : "info"}>
	{#snippet icon()}
		{#if merging}
			<GitMerge />
		{:else}
			<GitBranch />
		{/if}
	{/snippet}
	<div
		class="text-callout text-text flex-1 overflow-hidden flex items-center gap-1 whitespace-nowrap"
	>
		{#if operation.kind === "merge"}
			<span class="shrink-0">Merging</span>
			{#if operation.source !== null}
				<BranchChip name={operation.source} />
			{/if}
			{#if operation.target !== null}
				<span class="shrink-0">into</span>
				<BranchChip name={operation.target} />
			{/if}
		{:else if operation.kind === "cherry_pick" || operation.kind === "revert"}
			<span class="shrink-0"
				>{operation.kind === "cherry_pick"
					? "Cherry-picking"
					: "Reverting"}</span
			>
			{#if operation.commit !== null}
				<CommitChip oid={operation.commit.oid} />
				<span class="truncate min-w-0">{operation.commit.summary}</span>
			{/if}
		{:else}
			<span class="truncate min-w-0">{IN_A_TERMINAL[operation.kind]}</span>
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
</Banner>
