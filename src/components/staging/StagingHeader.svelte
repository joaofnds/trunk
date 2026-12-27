<script lang="ts">
import type { DirectoryExpansion } from "../../lib/files/file-tree-expansion.svelte.js";
import { plural } from "../../lib/plural.js";
import type { StagingLists } from "../../lib/staging/staging-lists.svelte.js";
import BranchChip from "../BranchChip.svelte";
import FileViewControls from "../files/FileViewControls.svelte";
import ListFilter from "../ListFilter.svelte";
import NoBranchChip from "./NoBranchChip.svelte";

interface Props {
	repoPath: string;
	lists: StagingLists;
	known: boolean;
	branch: string | null;
	branchless: boolean;
	compact: boolean;
	treeMode: boolean;
	expansion: DirectoryExpansion;
	onsetexpanded: (expanded: boolean) => void;
	ontreeviewtoggle: () => void;
}

const {
	repoPath,
	lists,
	known,
	branch,
	branchless,
	compact,
	treeMode,
	expansion,
	onsetexpanded,
	ontreeviewtoggle,
}: Props = $props();

let filter = $state<ListFilter>();
let filtering = $state(false);

const counted = $derived.by(() => {
	if (lists.total === 0) return "No changes";

	return `${compact ? lists.total : plural(lists.total, "file")} changed`;
});

export function focusFilter() {
	filter?.focus();
}
</script>

<div
	class={[
		"h-bar bg-surface-raised shadow-hairline flex items-center justify-center shrink-0",
		compact ? "gap-1 px-2" : "gap-2 px-3",
	]}
>
	{#if !filtering}
		<span
			class={[
				"flex-1 flex items-center min-w-0",
				compact ? "gap-1" : "gap-2 justify-center",
			]}
		>
			{#if known}
				<span class="shrink-0 text-callout text-text">{counted}</span>
				{#if branch || branchless}
					<span class={compact ? "sr-only" : "text-small text-text-muted"}
						>on</span
					>
				{/if}
			{/if}
			{#if branch}
				<BranchChip name={branch} />
			{:else if branchless}
				<NoBranchChip {repoPath} />
			{/if}
		</span>
	{/if}
	<ListFilter
		bind:this={filter}
		label="Filter files"
		bind:query={lists.query}
		bind:open={filtering}
	/>
	<FileViewControls
		{treeMode}
		{expansion}
		{onsetexpanded}
		onbulkkeydown={(event) => filter?.handleKeydown(event)}
		onviewtoggle={ontreeviewtoggle}
	/>
</div>
