<script lang="ts">
import type { Snippet } from "svelte";
import type { FileStatus } from "../../lib/command-replies.js";
import { showFilePathMenu } from "../../lib/files/file-menu.js";
import type { FileKey } from "../../lib/files/file-status.js";
import { FileTreeExpansion } from "../../lib/files/file-tree-expansion.svelte.js";
import {
	type FileLineCounts,
	linesChangedIn,
} from "../../lib/files/line-counts.js";
import { createPathFilter } from "../../lib/files/path-filter.js";
import { filterShortcut } from "../../lib/filter-shortcut.js";
import { plural } from "../../lib/plural.js";
import type { FileTallies } from "../../lib/review/comment-tallies.js";
import PaneBar from "../../lib/ui/PaneBar.svelte";
import ListFilter from "../ListFilter.svelte";
import FileViewControls from "./FileViewControls.svelte";
import LineCounts from "./LineCounts.svelte";
import TreeFileList from "./TreeFileList.svelte";

const {
	files,
	lineCounts,
	selectedFile,
	onfileselect,
	treeViewEnabled,
	ontreeviewtoggle,
	repoPath,
	onfilehistory,
	commentTallies,
	fill = false,
	basis,
}: {
	files: readonly FileStatus[];
	lineCounts: FileLineCounts;
	selectedFile: FileKey | null;
	onfileselect: (path: FileKey) => void;
	treeViewEnabled: boolean;
	ontreeviewtoggle: () => void;
	repoPath: string;
	onfilehistory: ((file: FileStatus) => void) | null;
	commentTallies: FileTallies;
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
		onfilehistory: onfilehistory && (() => onfilehistory(file)),
	});
}
</script>

<div
	class={fill ? "flex min-h-0 flex-1 flex-col" : undefined}
	{@attach filterShortcut(() => filter.focus())}
>
	<div class="@container shrink-0">
		<PaneBar wraps={open}>
			<div
				class={open
					? "flex shrink-0"
					: "totals min-w-0 flex-1 flex items-center justify-between gap-x-2"}
			>
				<span
					aria-live="polite"
					class={open
						? "text-small tabular-nums text-text-muted shrink-0"
						: "text-callout font-semibold text-text truncate"}
					data-tooltip={open
						? undefined
						: `${plural(files.length, "file")} changed`}
					data-tooltip-shows="when-cut"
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
				{#if !open}
					<LineCounts lines={linesChangedIn(files, lineCounts)} />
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
					onsetexpanded={(expanded) => expansion.setAll(expanded)}
					onbulkkeydown={(event) => filter?.handleKeydown(event)}
					onviewtoggle={ontreeviewtoggle}
				/>
			</div>
		</PaneBar>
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
		{lineCounts}
	/>
</div>

<style>
.filter-controls {
	flex: 1 1 max-content;
}

/* The second line is there before the counts are, so the list under the bar
   does not move as they arrive. */
@container (max-width: 16rem) {
	.totals {
		display: grid;
		grid-template-rows: auto minmax(1lh, auto);
		justify-items: start;
	}
}
</style>
