<script lang="ts">
import AlertTriangle from "@lucide/svelte/icons/alert-triangle";
import type { Operation } from "../../lib/command-replies.js";
import Banner from "../../lib/ui/Banner.svelte";
import BranchChip from "../BranchChip.svelte";
import CommitChip from "../CommitChip.svelte";

interface Props {
	rebase: Extract<Operation, { readonly kind: "rebase" }>;
	resolved: boolean;
}

const { rebase, resolved }: Props = $props();
</script>

{#if !resolved}
	<Banner tone="warning">
		{#snippet icon()}
			<AlertTriangle />
		{/snippet}
		<span class="text-callout text-text">Rebase conflicts detected</span>
	</Banner>
{/if}
<div
	class="h-bar shadow-hairline px-3 flex items-center justify-center gap-2 shrink-0 text-small text-text-muted"
>
	Rebasing
	{#if rebase.branch}
		<BranchChip name={rebase.branch} />
	{/if}
	onto
	{#if rebase.onto?.branch}
		<BranchChip name={rebase.onto.branch} />
	{:else if rebase.onto}
		<CommitChip oid={rebase.onto.commit} />
	{/if}
</div>
