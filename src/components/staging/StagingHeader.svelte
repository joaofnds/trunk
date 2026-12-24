<script lang="ts">
import type { DirectoryExpansion } from "../../lib/files/file-tree-expansion.svelte.js";
import { plural } from "../../lib/plural.js";
import type { StagingLists } from "../../lib/staging/staging-lists.svelte.js";
import BranchChip from "../BranchChip.svelte";
import FileViewControls from "../files/FileViewControls.svelte";
import ListFilter from "../ListFilter.svelte";

interface Props {
	lists: StagingLists;
	/** The branch checked out, or undefined while there is none. */
	branch: string | undefined;
	/** Whether the panel is too narrow for the whole sentence. */
	compact: boolean;
	treeMode: boolean;
	expansion: DirectoryExpansion;
	onsetexpanded: (expanded: boolean) => void;
	ontreeviewtoggle: () => void;
}

const {
	lists,
	branch,
	compact,
	treeMode,
	expansion,
	onsetexpanded,
	ontreeviewtoggle,
}: Props = $props();

let filter = $state<ListFilter>();
let filtering = $state(false);

export function focusFilter() {
	filter?.focus();
}
</script>

<div
	class={[
		"h-bar bg-surface-raised shadow-hairline py-0 flex items-center justify-center shrink-0",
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
			<span class="shrink-0 text-callout text-text">
				{compact ? lists.total : plural(lists.total, "file")}
				changed
			</span>
			{#if branch}
				<span class={compact ? "sr-only" : "text-small text-text-muted"}
					>on</span
				>
				<BranchChip name={branch} />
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
