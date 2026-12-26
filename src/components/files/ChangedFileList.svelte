<script lang="ts">
import type { Snippet } from "svelte";
import type { DiffStat, FileStatus } from "../../lib/command-replies.js";
import { showFilePathMenu } from "../../lib/files/file-menu.js";
import type { FileKey } from "../../lib/files/file-status.js";
import { FileTreeExpansion } from "../../lib/files/file-tree-expansion.svelte.js";
import { createPathFilter } from "../../lib/files/path-filter.js";
import { filterShortcut } from "../../lib/filter-shortcut.js";
import { plural } from "../../lib/plural.js";
import type { TallyMap } from "../../lib/review/comment-tallies.js";
import ListFilter from "../ListFilter.svelte";
import FileViewControls from "./FileViewControls.svelte";
import TreeFileList from "./TreeFileList.svelte";

let {
	files,
	stat,
	selectedFile,
	onfileselect,
	treeViewEnabled,
	ontreeviewtoggle,
	repoPath,
	onfilehistory,
	commentTallies = new Map(),
	fill = false,
	basis,
}: {
	files: readonly FileStatus[];
	stat: DiffStat | null;
	selectedFile: FileKey | null;
	onfileselect: (path: FileKey) => void;
	treeViewEnabled: boolean;
	ontreeviewtoggle: () => void;
	repoPath: string;
	onfilehistory: ((file: FileStatus) => void) | undefined;
	commentTallies?: TallyMap;
	fill?: boolean;
	basis?: Snippet | undefined;
} = $props();

let query = $state("");
let open = $state(false);
let filter: ListFilter;
let tree = $state<TreeFileList | null>(null);
const expansion = new FileTreeExpansion(
	() => treeViewEnabled,
	() => query,
);
const filterPaths = $derived(createPathFilter(files));
const matches = $derived(filterPaths(query));

function showContextMenu(event: MouseEvent, path: FileKey, file: FileStatus) {
	void showFilePathMenu({
		opener: event,
		repoPath,
		path,
		oldPath: file.old_path,
		onfilehistory: onfilehistory && (() => onfilehistory?.(file)),
	});
}
</script>

<div
	class={fill ? "flex min-h-0 flex-1 flex-col" : undefined}
	use:filterShortcut={() => filter.focus()}
>
	<div
		class="min-h-bar py-1 px-3 flex items-center gap-1 shadow-hairline shrink-0"
		class:flex-wrap={open && treeViewEnabled}
	>
		<div
			class={open
				? "shrink-0"
				: "min-w-0 flex-1 flex flex-wrap items-center justify-between gap-x-1"}
		>
			<span
				aria-live="polite"
				class={open
					? "text-small tabular-nums text-text-muted shrink-0"
					: "text-callout font-medium text-text"}
			>
				{#if open}
					<span class="sr-only"
						>{matches.length} of {plural(files.length, "file")} changed</span
					>
					<span aria-hidden="true">{matches.length} / {files.length}</span>
				{:else}
					{plural(files.length, "file")} changed
				{/if}
			</span>
			{#if !open && stat && (stat.insertions > 0 || stat.deletions > 0)}
				<span class="inline-flex flex-wrap gap-x-2 font-mono text-caption">
					{#if stat.insertions > 0}
						<span class="text-diff-add">+{stat.insertions}</span>
					{/if}
					{#if stat.deletions > 0}
						<span class="text-diff-delete">−{stat.deletions}</span>
					{/if}
				</span>
			{/if}
		</div>
		<div
			class="flex items-center gap-1"
			class:filter-controls={open}
			class:min-w-0={open}
			class:shrink-0={!open}
		>
			<ListFilter
				bind:this={filter}
				label="Filter files"
				bind:query
				bind:open
			/>
			<FileViewControls
				treeMode={treeViewEnabled}
				expansion={tree?.directoryExpansion() ?? "empty"}
				onsetexpanded={(expanded) => tree?.setDirectoriesExpanded(expanded)}
				onbulkkeydown={(event) => filter?.handleKeydown(event)}
				onviewtoggle={ontreeviewtoggle}
			/>
		</div>
	</div>
	{@render basis?.()}
	{#if query && matches.length === 0}
		<p class="px-3 py-2 text-small text-text-muted">No matching files</p>
	{/if}
	<TreeFileList
		bind:this={tree}
		label="Changed files"
		files={matches}
		treeMode={treeViewEnabled}
		{expansion}
		staging={null}
		onfileclick={onfileselect}
		selectedPath={selectedFile}
		onfilecontextmenu={showContextMenu}
		{commentTallies}
	/>
</div>

<style>
.filter-controls {
	flex: 1 1 max-content;
}
</style>
