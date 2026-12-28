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
	operation: Operation;
	stopped: StoppedOperation;
	resolved: boolean;
}

const { operation, stopped, resolved }: Props = $props();

const IN_A_TERMINAL: Record<OperationInATerminal, string> = {
	bisect: "Bisecting in your terminal",
	apply_mailbox: "Applying patches in your terminal",
};

interface Side {
	readonly says: string;
	readonly branch: string | null;
	readonly commit?: string;
}

const merging = $derived(operation.kind === "merge");
const picking = $derived(
	operation.kind === "cherry_pick" || operation.kind === "revert"
		? operation.kind
		: null,
);
</script>

{#snippet side({ says, branch, commit }: Side)}
	<span class="flex max-w-full items-center gap-1">
		<span class="shrink-0">{says}</span>
		{#if branch !== null}
			<BranchChip name={branch} />
		{:else if commit !== undefined}
			<CommitChip oid={commit} />
		{/if}
	</span>
{/snippet}

<Banner
	tone={merging || !resolved ? "warning" : "info"}
	data-testid="operation-banner"
>
	{#snippet icon()}
		{#if merging}
			<GitMerge />
		{:else}
			<GitBranch />
		{/if}
	{/snippet}
	<div class="flex min-w-0 flex-1 flex-wrap items-center gap-x-2 gap-y-1">
		<div
			class="flex min-w-0 max-w-full flex-auto items-center gap-1 overflow-hidden whitespace-nowrap text-callout text-text"
		>
			{#if operation.kind === "merge"}
				<div class="flex min-w-0 flex-wrap items-center gap-1">
					{@render side({ says: "Merging", branch: operation.source })}
					{#if operation.target !== null}
						{@render side({ says: "into", branch: operation.target })}
					{/if}
				</div>
			{:else if operation.kind === "rebase"}
				<div class="flex min-w-0 flex-wrap items-center gap-1">
					{@render side({ says: "Rebasing", branch: operation.branch })}
					{#if operation.onto !== null}
						{@render side({ says: "onto", ...operation.onto })}
					{/if}
				</div>
			{:else if operation.kind === "cherry_pick" || operation.kind === "revert"}
				<span class="shrink-0"
					>{operation.kind === "cherry_pick"
						? "Cherry-picking"
						: "Reverting"}</span
				>
				{#if operation.commit !== null}
					<CommitChip oid={operation.commit.oid} />
					<span
						class="truncate min-w-0"
						data-tooltip={operation.commit.summary}
						data-tooltip-shows="when-cut"
						>{operation.commit.summary}</span
					>
				{/if}
			{:else}
				<span class="truncate min-w-0">{IN_A_TERMINAL[operation.kind]}</span>
			{/if}
		</div>
		{#if picking !== null}
			<div class="ml-auto flex shrink-0 gap-1">
				<Button
					size="sm"
					variant="success"
					onclick={() => stopped.continuePick(picking)}
					busy={stopped.isRunning("continue")}
					held={stopped.isHeld("continue")}
					disabled={!resolved}
					>Continue</Button
				>
				<Button
					size="sm"
					variant="danger"
					onclick={() => stopped.abort(picking)}
					busy={stopped.isRunning("abort")}
					held={stopped.isHeld("abort")}
					>Abort</Button
				>
			</div>
		{/if}
	</div>
</Banner>
