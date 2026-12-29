<script lang="ts">
import type { Snippet } from "svelte";
import { ROW_HEIGHT } from "../../lib/chrome-heights.js";
import type { ReviewSnapshots } from "../../lib/command-replies.js";
import { buildTree } from "../../lib/files/build-tree.js";
import type { FileKey } from "../../lib/files/file-status.js";
import {
	type DirectoryExpansion,
	describeExpansion,
} from "../../lib/files/file-tree-expansion.svelte.js";
import { collectDirPaths } from "../../lib/files/flatten-tree.js";
import { plural } from "../../lib/plural.js";
import { resolveViewOid } from "../../lib/review/comment-matching.js";
import {
	fileTalliesForOid,
	type TallyMap,
} from "../../lib/review/comment-tallies.js";
import type { SectionExtent } from "../../lib/staging/section-heights.svelte.js";
import type { StagingActions } from "../../lib/staging/staging-actions.svelte.js";
import type { StagingLists } from "../../lib/staging/staging-lists.svelte.js";
import type { StagingMenus } from "../../lib/staging/staging-menus.js";
import type {
	StagingFile,
	StagingSection,
} from "../../lib/staging/working-tree-file.js";
import Badge from "../../lib/ui/Badge.svelte";
import FoldChevron from "../../lib/ui/FoldChevron.svelte";
import Row from "../../lib/ui/Row.svelte";
import TreeFileList from "../files/TreeFileList.svelte";

interface Props {
	section: StagingSection;
	lists: StagingLists;
	actions: StagingActions;
	menus: StagingMenus;
	/** What the files listed are, as in "staged files". */
	fileState: string;
	/** What the header counts where it is too narrow for its label. */
	compactNoun: string | null;
	treeMode: boolean;
	/** Its share of the height the open sections divide, or null where it is as
	 *  tall as its rows. */
	share: number | null;
	selected: StagingFile | null;
	commentTallies: TallyMap;
	snapshots: ReviewSnapshots;
	onselect: (path: FileKey, section: StagingSection) => void;
	bulkActions: Snippet<[count: number]>;
}

const {
	section,
	lists,
	actions: stagingActions,
	menus,
	fileState,
	compactNoun,
	treeMode,
	share,
	selected,
	commentTallies,
	snapshots,
	onselect,
	bulkActions,
}: Props = $props();

/** So the first files staged show where the user is still working in the list
 *  above, which holds its edge while the pointer is near it. */
const FEWEST_ROWS = 2 * ROW_HEIGHT;

let box = $state<HTMLElement>();
let tree = $state<TreeFileList>();

const list = $derived(lists[section]);
const ofRows = $derived(stagingActions.ofRows[section]);
const filtered = $derived(lists.query !== "");
const shown = $derived(list.matches.length);
const total = $derived(list.files.length);
/** The oid the section's diff reads its comments by, so a badge never
 *  disagrees with the diff. */
const oid = $derived(
	resolveViewOid({ kind: section, commitOid: null, snapshots }),
);
const foldedExpansion = $derived.by((): DirectoryExpansion => {
	if (!treeMode) return "empty";

	const nodes = buildTree(list.matches);
	const folders = collectDirPaths(nodes);

	return describeExpansion(folders, {
		open: lists.expansion.expandedPaths(nodes, folders),
	});
});

export function extents(): readonly SectionExtent[] {
	if (!box || !tree) return [];

	const { top, height } = box.getBoundingClientRect();
	const { given, whole } = tree.heights();
	const needed = height - given + Math.max(whole, FEWEST_ROWS);

	return [{ section, top, height, needed }];
}

export function directoryExpansion(): DirectoryExpansion {
	return tree ? tree.directoryExpansion() : foldedExpansion;
}

export function preserveViewportForBulkChange(expanded: boolean) {
	tree?.preserveViewportForBulkChange(expanded);
}
</script>

<div
	bind:this={box}
	data-testid="staging-{section}-section"
	class="@container flex flex-col overflow-hidden min-h-0"
	class:flex-1={share !== null}
	style:flex-grow={share}
	class:shrink-0={!list.open}
	class:shadow-hairline-top={lists.followsFiles(section)}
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
					>{fileState} <span class="noun">files</span></span
				>
				<Badge variant="label" tone="muted"
					>{filtered ? `${shown} of ${total}` : total}</Badge
				>
			</span>
		{/if}
		{#snippet actions()}
			{#if shown > 0}
				{@render bulkActions(shown)}
			{/if}
		{/snippet}
	</Row>

	{#if list.open}
		<TreeFileList
			bind:this={tree}
			label="{fileState} files"
			files={list.matches}
			{treeMode}
			expansion={lists.expansion}
			staging={{
				action: ofRows.action,
				busy: stagingActions.busy,
				onfile: (path) => ofRows.file(path),
				onfolder: (folder) => ofRows.folder(list.under(folder)),
				onfoldermenu: (event, folder) =>
					menus.openFolder(section, folder, event),
			}}
			onfileclick={(path) => onselect(path, section)}
			onfilecontextmenu={(event, _path, file) =>
				menus.openFile(section, file, event)}
			selectedPath={selected?.kind === section ? selected.path : null}
			commentTallies={fileTalliesForOid(commentTallies, oid)}
		/>
	{/if}
</div>

<style>
@container (max-width: 16rem) {
	.noun {
		display: none;
	}
}
</style>
