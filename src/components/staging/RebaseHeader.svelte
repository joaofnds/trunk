<script lang="ts">
import AlertTriangle from "@lucide/svelte/icons/alert-triangle";
import type { OperationInfo } from "../../lib/command-replies.js";
import BranchChip from "../BranchChip.svelte";
import CommitChip from "../CommitChip.svelte";

interface Props {
	operation: OperationInfo;
	/** Whether no file is left in conflict. */
	resolved: boolean;
}

const { operation, resolved }: Props = $props();
</script>

{#if !resolved}
	<div
		class="h-bar bg-badge-warning-bg shadow-hairline flex items-center justify-center gap-2 shrink-0"
	>
		<span class="text-badge-warning inline-flex items-center">
			<AlertTriangle size={12} />
		</span>
		<span class="text-callout font-semibold text-badge-warning"
			>Rebase conflicts detected</span
		>
	</div>
{/if}
<div
	class="h-bar shadow-hairline py-0 px-3 flex items-center justify-center gap-2 shrink-0 text-small text-text-muted"
>
	Rebasing
	{#if operation.source_branch}
		<BranchChip name={operation.source_branch} />
	{/if}
	onto
	{#if operation.target_branch}
		<BranchChip name={operation.target_branch} />
	{:else if operation.onto_oid}
		<CommitChip oid={operation.onto_oid} />
	{/if}
</div>
