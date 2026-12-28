<script lang="ts">
import type { DirectoryExpansion } from "../../lib/files/file-tree-expansion.svelte.js";
import { plural } from "../../lib/plural.js";
import type { StagingLists } from "../../lib/staging/staging-lists.svelte.js";
import PaneBar from "../../lib/ui/PaneBar.svelte";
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

<PaneBar raised lead={filtering ? "mark" : "words"}>
	{#if !filtering}
		<span class="flex min-w-0 flex-1 items-center gap-2">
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
	<div
		class={[
			"flex items-center gap-1",
			filtering ? "min-w-0 flex-1" : "shrink-0",
		]}
	>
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
</PaneBar>
