<script lang="ts">
import Trash2 from "@lucide/svelte/icons/trash-2";
import { untrack } from "svelte";
import type {
	ReviewSnapshots,
	WorkingTreeStatus,
} from "../../lib/command-replies.js";
import type { FileKey } from "../../lib/files/file-status.js";
import { combinedExpansion } from "../../lib/files/file-tree-expansion.svelte.js";
import type { ShownFile } from "../../lib/files/shown-file.js";
import { filterShortcut } from "../../lib/filter-shortcut.js";
import { ConflictedFiles } from "../../lib/merge/conflicted-files.js";
import type { MergePicksStore } from "../../lib/merge/merge-picks.js";
import type { OpenMessageEditor } from "../../lib/message-editor.js";
import { StoppedOperation } from "../../lib/repo/stopped-operation.svelte.js";
import type { TallyMap } from "../../lib/review/comment-tallies.js";
import type { CommitFormSession } from "../../lib/staging/commit-form-session.svelte.js";
import { StagingActions } from "../../lib/staging/staging-actions.svelte.js";
import { StagingLists } from "../../lib/staging/staging-lists.svelte.js";
import { StagingMenus } from "../../lib/staging/staging-menus.js";
import { WorkingTree } from "../../lib/staging/working-tree.svelte.js";
import type {
	StagingSection as Section,
	StagingAction,
	StagingFile,
} from "../../lib/staging/working-tree-file.js";
import Button from "../../lib/ui/Button.svelte";
import Splitter from "../../lib/ui/Splitter.svelte";
import CommitForm from "./CommitForm.svelte";
import MergeFooter from "./MergeFooter.svelte";
import OperationBanner from "./OperationBanner.svelte";
import RebaseFooter, {
	DEFAULT_REBASE_FOOTER_HEIGHT,
} from "./RebaseFooter.svelte";
import RebaseHeader from "./RebaseHeader.svelte";
import StagingHeader from "./StagingHeader.svelte";
import StagingSection from "./StagingSection.svelte";

interface Props {
	repoPath: string;
	mergePicks: MergePicksStore;
	currentBranch: string | undefined;
	commitFormSession: CommitFormSession;
	selected: StagingFile | null;
	treeViewEnabled: boolean;
	snapshots: ReviewSnapshots;
	commentTallies: TallyMap;
	onfileselect: (path: FileKey, section: Section) => void;
	onfileadvance: (path: FileKey, section: Section) => void;
	onstatuschange: (status: WorkingTreeStatus) => void;
	ondraftsummaryfocuschange: (focused: boolean) => void;
	ontreeviewtoggle: () => void;
	onopenmessageeditor: OpenMessageEditor;
	onfilehistory: (shown: ShownFile) => void;
}

const {
	repoPath,
	mergePicks,
	currentBranch,
	commitFormSession,
	selected,
	treeViewEnabled,
	snapshots,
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
	openMessageEditor: (toEdit) => onopenmessageeditor(toEdit),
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

export function filteredFiles(section: Section) {
	return tree.known ? lists[section].matches : undefined;
}

export function optimisticMove(
	path: FileKey,
	from: Section,
	action: StagingAction,
) {
	tree.move(path, from, action);
}

export function refreshStatusOrReport(): Promise<void> {
	return tree.refresh();
}

/** A merge or a rebase in progress shows no commit form. */
export async function focusDraftSummary() {
	await commitForm?.focusDraftSummary();
}

function setFoldersExpanded(expanded: boolean) {
	for (const section of mounted) {
		section.preserveViewportForBulkChange(expanded);
	}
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
			commentTallies,
			snapshots,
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

		<div class="flex-1 flex flex-col overflow-hidden min-h-0">
			{#if lists.showsConflicted}
				<StagingSection
					bind:this={conflictedSection}
					{...shared}
					list={conflicted}
					label="Conflicted files"
					compactNoun={compact ? "conflict" : undefined}
					grows={conflicted.open && staged.open}
					rowAction="stage"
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
					rowAction="stage"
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
				rowAction="unstage"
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
