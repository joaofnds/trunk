<script lang="ts">
import Search from "@lucide/svelte/icons/search";
import { onMac } from "../../lib/keyboard.js";
import type { RebaseBase } from "../../lib/rebase/rebase-preview.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import Chip from "../../lib/ui/Chip.svelte";
import BranchChip from "../BranchChip.svelte";
import CommitChip from "../CommitChip.svelte";

interface Props {
	branch: string;
	base: RebaseBase;
	/** Whether the user changed the plan. */
	changed: boolean;
	/** Whether git is running the plan, which holds it as it is. */
	held: boolean;
	onfind: () => void;
	onreset: () => void;
}

const { branch, base, changed, held, onfind, onreset }: Props = $props();
</script>

<div
	class="flex h-bar shrink-0 items-center justify-between gap-2 bg-surface px-3 shadow-hairline"
>
	<div class="flex min-w-0 items-center gap-2">
		<span class="shrink-0 whitespace-nowrap text-body font-semibold text-text"
			>Interactive Rebase</span
		>
		<span
			class="rebase-toolbar-meta flex min-w-0 items-center gap-1 whitespace-nowrap text-callout text-text-muted"
			>Rebasing
			<BranchChip name={branch} />
			onto
			{#if base.kind === "branch"}
				<BranchChip name={base.name} />
			{:else if base.kind === "commit"}
				<CommitChip oid={base.oid} />
			{:else}
				<Chip variant="label">root</Chip>
			{/if}</span
		>
	</div>
	<div class="flex items-center gap-2">
		<Button
			icon
			size="sm"
			variant="ghost"
			aria-label="Find in rebase plan"
			tooltip={`Find in rebase plan (${onMac() ? "⌘" : "Ctrl+"}F)`}
			disabled={held}
			onclick={onfind}
			><Search size={14} /></Button
		>
		<Button size="sm" disabled={!changed || held} onclick={onreset}
			>Reset</Button
		>
	</div>
</div>
