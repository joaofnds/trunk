<script lang="ts">
import type { Snippet } from "svelte";
import { buildTree } from "../../lib/build-tree.js";
import type { FileStatus, ReviewSnapshots } from "../../lib/command-replies.js";
import {
	fileCountsForOid,
	fileTalliesForOid,
} from "../../lib/comment-counts.js";
import { resolveViewOid } from "../../lib/comment-matching.js";
import {
	type DirectoryExpansion,
	describeExpansion,
	type FileTreeExpansion,
} from "../../lib/file-tree-expansion.svelte.js";
import { collectDirPaths } from "../../lib/flatten-tree.js";
import { plural } from "../../lib/plural.js";
import type { StagingList } from "../../lib/staging-lists.svelte.js";
import type { StagingMenus } from "../../lib/staging-menus.js";
import type { ReviewTally } from "../../lib/types.js";
import Badge from "../../lib/ui/Badge.svelte";
import FoldChevron from "../../lib/ui/FoldChevron.svelte";
import Row from "../../lib/ui/Row.svelte";
import type {
	StagingFile,
	StagingSection,
} from "../../lib/working-tree-file.js";
import TreeFileList from "../TreeFileList.svelte";

interface Props {
	list: StagingList;
	label: string;
	/** Names one of its files, in place of the label, where the panel is too
	 *  narrow for both the label and the actions. */
	compactNoun?: string;
	/** Whether the text typed to filter the lists narrows this one. */
	filtered: boolean;
	treeMode: boolean;
	expansion: FileTreeExpansion;
	/** Whether it takes its share of the height the lists are given. */
	grows: boolean;
	/** The sign on each row's action. */
	actionSign: "+" | "−";
	busy: ReadonlySet<string>;
	/** The file whose diff is open, whichever list it is in. */
	selected: StagingFile | null;
	menus: StagingMenus;
	commentCounts: Map<string, number>;
	commentTallies: Map<string, ReviewTally>;
	snapshots: ReviewSnapshots;
	onselect: (path: string, section: StagingSection) => void;
	onfile: (path: string) => void;
	onfolder: (files: FileStatus[]) => void;
	/** The actions on every file the filter leaves, drawn while it leaves any. */
	actions: Snippet<[count: number]>;
}

const {
	list,
	label,
	compactNoun,
	filtered,
	treeMode,
	expansion,
	grows,
	actionSign,
	busy,
	selected,
	menus,
	commentCounts,
	commentTallies,
	snapshots,
	onselect,
	onfile,
	onfolder,
	actions: sectionActions,
}: Props = $props();

let tree = $state<TreeFileList>();

const { section } = $derived(list);
const shown = $derived(list.matches.length);
const total = $derived(list.files.length);
/** The oid the section's diff reads its comments by, so a badge never
 *  disagrees with the diff. A conflicted file has none, and takes none. */
const oid = $derived(
	resolveViewOid({ kind: section, commitOid: null, snapshots }),
);
const foldedExpansion = $derived.by((): DirectoryExpansion => {
	if (!treeMode) return "empty";

	const nodes = buildTree(list.matches);
	const folders = collectDirPaths(nodes);
	return describeExpansion(folders, expansion.expandedPaths(nodes, folders));
});

/** How its folders stand, folded away or not. */
export function directoryExpansion(): DirectoryExpansion {
	return tree ? tree.directoryExpansion() : foldedExpansion;
}

export function preserveViewportForBulkChange(expanded: boolean) {
	tree?.preserveViewportForBulkChange(expanded);
}
</script>

<div
	data-testid="staging-{section}-section"
	class="flex flex-col overflow-hidden min-h-0"
	class:flex-1={grows}
	class:shrink-0={!list.open}
>
	<Row
		variant="band"
		wrapActions
		reveal="always"
		onclick={() => (list.open = !list.open)}
	>
		<span class="text-text-muted inline-flex items-center mr-1">
			<FoldChevron open={list.open} />
		</span>
		{#if compactNoun}
			<span
				class="flex-1 min-w-0 truncate text-caption font-semibold text-text-muted"
			>
				{filtered ? `${shown} of ` : ""}{plural(total, compactNoun)}
			</span>
		{:else}
			<span class="flex-1 min-w-0 inline-flex items-center gap-2">
				<span class="min-w-0 truncate text-callout font-semibold text-text"
					>{label}</span
				>
				<Badge variant="label" tone="muted"
					>{filtered ? `${shown} of ${total}` : total}</Badge
				>
			</span>
		{/if}
		{#snippet actions()}
			{#if shown > 0}
				{@render sectionActions(shown)}
			{/if}
		{/snippet}
	</Row>

	{#if list.open}
		<TreeFileList
			bind:this={tree}
			files={list.matches}
			{treeMode}
			sharedExpansion={expansion}
			actionLabel={actionSign}
			loadingFiles={busy}
			onfileaction={onfile}
			onfileclick={(path) => onselect(path, section)}
			onfilecontextmenu={(anchor, _path, file) =>
				menus.openFile(section, file, anchor)}
			ondirectoryaction={(directory) => onfolder(list.under(directory))}
			ondirectorycontextmenu={(anchor, directory) =>
				menus.openFolder(section, directory, anchor)}
			selectedPath={selected?.kind === section ? selected.path : null}
			commentCounts={fileCountsForOid(commentCounts, oid)}
			commentTallies={fileTalliesForOid(commentTallies, oid)}
		/>
	{/if}
</div>
