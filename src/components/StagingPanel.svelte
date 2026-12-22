<script lang="ts">
import Trash2 from "@lucide/svelte/icons/trash-2";
import { untrack } from "svelte";
import type { OpenMessageEditor } from "../lib/branch-menu.js";
import type { WorkingTreeStatus } from "../lib/command-replies.js";
import type { CommitFormSession } from "../lib/commit-form-session.svelte.js";
import { ConflictedFiles } from "../lib/conflicted-files.js";
import { combinedExpansion } from "../lib/file-tree-expansion.svelte.js";
import { filterShortcut } from "../lib/filter-shortcut.js";
import type { MergePicksStore } from "../lib/merge-picks.js";
import type { ReviewCommentsManager } from "../lib/review-comments.svelte.js";
import type { ShownFile } from "../lib/shown-file.js";
import { StagingActions } from "../lib/staging-actions.svelte.js";
import { StagingLists } from "../lib/staging-lists.svelte.js";
import { StagingMenus } from "../lib/staging-menus.js";
import { StoppedOperation } from "../lib/stopped-operation.svelte.js";
import type { ReviewTally } from "../lib/types.js";
import Button from "../lib/ui/Button.svelte";
import Splitter from "../lib/ui/Splitter.svelte";
import { WorkingTree } from "../lib/working-tree.svelte.js";
import type {
	StagingSection as Section,
	StagingAction,
	StagingFile,
} from "../lib/working-tree-file.js";
import CommitForm from "./CommitForm.svelte";
import MergeFooter from "./staging/MergeFooter.svelte";
import OperationBanner from "./staging/OperationBanner.svelte";
import RebaseFooter, {
	DEFAULT_REBASE_FOOTER_HEIGHT,
} from "./staging/RebaseFooter.svelte";
import RebaseHeader from "./staging/RebaseHeader.svelte";
import StagingHeader from "./staging/StagingHeader.svelte";
import StagingSection from "./staging/StagingSection.svelte";

interface Props {
	/** The repository it stages, for as long as it is mounted. */
	repoPath: string;
	mergePicks: MergePicksStore;
	/** The branch checked out, or undefined while there is none. */
	currentBranch?: string;
	commitFormSession: CommitFormSession;
	/** The file whose diff is open, whichever list it was opened from. */
	selected: StagingFile | null;
	treeViewEnabled: boolean;
	reviewComments: ReviewCommentsManager;
	commentCounts: Map<string, number>;
	commentTallies: Map<string, ReviewTally>;
	onfileselect: (path: string, section: Section) => void;
	/** Told that an action takes a file off the list it was in. */
	onfileadvance: (path: string, section: Section) => void;
	onstatuschange: (status: WorkingTreeStatus) => void;
	ondraftsummaryfocuschange: (focused: boolean) => void;
	ontreeviewtoggle: () => void;
	onopenmessageeditor: OpenMessageEditor;
	/** Presses for the history of a file on the side its diff names. */
	onfilehistory: (shown: ShownFile) => void;
}

const {
	repoPath,
	mergePicks,
	currentBranch,
	commitFormSession,
	selected,
	treeViewEnabled,
	reviewComments,
	commentCounts,
	commentTallies,
	onfileselect,
	onfileadvance,
	onstatuschange,
	ondraftsummaryfocuschange,
	ontreeviewtoggle,
	onopenmessageeditor,
	onfilehistory,
}: Props = $props();

const NARROW = 280;

const repo = untrack(() => repoPath);
const tree = new WorkingTree(repo, {
	onstatus: (status) => onstatuschange(status),
});
const lists = new StagingLists(tree, () => treeViewEnabled);
const actions = new StagingActions(repo, {
	tree,
	lists,
	conflicts: new ConflictedFiles(
		repo,
		untrack(() => mergePicks),
	),
	onadvance: (path, from) => onfileadvance(path, from),
});
const menus = new StagingMenus(repo, {
	lists,
	actions,
	onselect: (path, section) => onfileselect(path, section),
	onfilehistory: (shown) => onfilehistory(shown),
});
const stopped = new StoppedOperation(repo, {
	openMessageEditor: (message, title) => onopenmessageeditor(message, title),
	onsettled: () => tree.refresh(),
});

let width = $state(0);
let rebaseFooterHeight = $state(DEFAULT_REBASE_FOOTER_HEIGHT);
let header = $state<StagingHeader>();
let commitForm = $state<CommitForm>();
let conflictedSection = $state<StagingSection>();
let unstagedSection = $state<StagingSection>();
let stagedSection = $state<StagingSection>();

const { conflicted, unstaged, staged } = lists;
const compact = $derived(width > 0 && width < NARROW);
const mounted = $derived(
	[conflictedSection, unstagedSection, stagedSection].filter(
		(section) => section !== undefined && section !== null,
	),
);
const expansion = $derived(
	combinedExpansion(mounted.map((section) => section.directoryExpansion())),
);

/** The files `section` lists, or undefined while they are being read. */
export function filteredFiles(section: Section) {
	return tree.known ? lists[section].matches : undefined;
}

export function optimisticMove(
	path: string,
	from: Section,
	action: StagingAction,
) {
	tree.move(path, from, action);
}

export function refreshStatusOrReport(): Promise<void> {
	return tree.refresh();
}

/** Focuses the commit draft's Summary. A merge or a rebase in progress shows
 *  no commit form, so there is nothing to focus then. */
export async function focusDraftSummary() {
	await commitForm?.focusDraftSummary();
}

function setFoldersExpanded(expanded: boolean) {
	for (const section of mounted)
		section.preserveViewportForBulkChange(expanded);
	lists.expansion.setAll(expanded);
}
</script>

{#snippet conflictedActions(count: number)}
	<Button
		size="sm"
		variant="success"
		onclick={() => actions.resolve(conflicted.matches)}
	>
		{lists.bulkLabel("Resolve", count, "Mark All Resolved")}
	</Button>
{/snippet}

{#snippet unstagedActions(count: number)}
	<Button
		icon
		size="sm"
		variant="danger"
		onclick={() => actions.discardAll()}
		aria-label={lists.bulkLabel("Discard", count, "Discard all changes")}
		tooltip={lists.bulkLabel("Discard", count, "Discard All")}
	>
		<Trash2 size={14} aria-hidden="true" />
	</Button>
	<Button
		size="sm"
		variant="success"
		onclick={() => actions.stageAll()}
		aria-label={lists.bulkLabel("Stage", count, "Stage all changes")}
	>
		{lists.bulkLabel("Stage", count, "Stage All")}
	</Button>
{/snippet}

{#snippet stagedActions(count: number)}
	<Button
		size="sm"
		variant="warning"
		onclick={() => actions.unstageAll()}
		aria-label={lists.bulkLabel("Unstage", count, "Unstage all")}
	>
		{lists.bulkLabel("Unstage", count, "Unstage All")}
	</Button>
{/snippet}

<div
	bind:clientWidth={null, (measured) => (width = measured ?? 0)}
	use:filterShortcut={() => header?.focusFilter()}
	class="w-full min-w-0 flex flex-col h-full overflow-hidden bg-surface"
>
	{#if tree.bare}
		<p class="m-auto px-4 text-body text-center text-text-muted">
			This is a bare repository. It has no working tree, so there are no changes
			to stage or commit.
		</p>
	{:else}
		{@const { operation, rebasing, merging, resolved } = tree}
		{@const shared = {
			filtered: lists.query !== "",
			treeMode: treeViewEnabled,
			expansion: lists.expansion,
			busy: actions.busy,
			selected,
			menus,
			commentCounts,
			commentTallies,
			snapshots: reviewComments.snapshots,
			onselect: onfileselect,
		}}
		<StagingHeader
			bind:this={header}
			{lists}
			branch={currentBranch}
			{compact}
			treeMode={treeViewEnabled}
			{expansion}
			onsetexpanded={setFoldersExpanded}
			{ontreeviewtoggle}
		/>
		{#if operation && rebasing}
			<RebaseHeader {operation} {resolved} />
		{:else if operation}
			<OperationBanner {operation} {stopped} {resolved} />
		{/if}

		<!-- The staged list shares the height with the open list above it. With
		     either folded the open one takes what its files need. -->
		<div class="flex-1 flex flex-col overflow-hidden min-h-0">
			{#if lists.showsConflicted}
				<StagingSection
					bind:this={conflictedSection}
					{...shared}
					list={conflicted}
					label="Conflicted files"
					compactNoun={compact ? "conflict" : undefined}
					grows={conflicted.open && staged.open}
					actionSign="+"
					onfile={(path) => actions.resolveFile(path)}
					onfolder={(files) => actions.resolve(files)}
					actions={conflictedActions}
				/>
			{/if}
			{#if lists.showsUnstaged}
				<StagingSection
					bind:this={unstagedSection}
					{...shared}
					list={unstaged}
					label="Unstaged files"
					grows={unstaged.open && staged.open}
					actionSign="+"
					onfile={(path) => actions.stageFile(path)}
					onfolder={(files) => actions.stage(files)}
					actions={unstagedActions}
				/>
			{/if}
			<StagingSection
				bind:this={stagedSection}
				{...shared}
				list={staged}
				label={merging || rebasing ? "Resolved files" : "Staged files"}
				grows={staged.open && unstaged.open}
				actionSign="−"
				onfile={(path) => actions.unstageFile(path)}
				onfolder={(files) => actions.unstage(files)}
				actions={stagedActions}
			/>
			{#if !(unstaged.open && staged.open)}
				<div class="flex-1"></div>
			{/if}
		</div>

		{#if operation && rebasing}
			<RebaseFooter
				{operation}
				{stopped}
				{resolved}
				bind:height={rebaseFooterHeight}
			/>
		{:else if merging}
			<MergeFooter {stopped} {resolved} />
		{:else}
			<Splitter variant="bar" fixed />
			<CommitForm
				{repoPath}
				stagedCount={staged.files.length}
				showStagedCount={lists.query !== ""}
				session={commitFormSession}
				{ondraftsummaryfocuschange}
				bind:this={commitForm}
			/>
		{/if}
	{/if}
</div>
