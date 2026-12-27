<script lang="ts">
import Trash2 from "@lucide/svelte/icons/trash-2";
import { untrack } from "svelte";
import type { ReviewSnapshots } from "../../lib/command-replies.js";
import { hiddenIn, includingHidden } from "../../lib/diff/hidden-whitespace.js";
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
import { SectionHeights } from "../../lib/staging/section-heights.svelte.js";
import { StagingActions } from "../../lib/staging/staging-actions.svelte.js";
import { StagingLists } from "../../lib/staging/staging-lists.svelte.js";
import { StagingMenus } from "../../lib/staging/staging-menus.js";
import type { WorkingTree } from "../../lib/staging/working-tree.svelte.js";
import type {
	StagingSection as Section,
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
	workingTree: WorkingTree;
	mergePicks: MergePicksStore;
	currentBranch: string | null;
	detached: boolean;
	commitFormSession: CommitFormSession;
	selected: StagingFile | null;
	treeViewEnabled: boolean;
	snapshots: ReviewSnapshots;
	commentTallies: TallyMap;
	onfileselect: (path: FileKey, section: Section) => void;
	onfileadvance: (path: FileKey, section: Section) => void;
	ontreeviewtoggle: () => void;
	onopenmessageeditor: OpenMessageEditor;
	onfilehistory: (shown: ShownFile) => void;
}

const {
	repoPath,
	workingTree,
	mergePicks,
	currentBranch,
	detached,
	commitFormSession,
	selected,
	treeViewEnabled,
	snapshots,
	commentTallies,
	onfileselect,
	onfileadvance,
	ontreeviewtoggle,
	onopenmessageeditor,
	onfilehistory,
}: Props = $props();

const NARROW = 280;
/** Below this the header has no room for the whole count, "no branch" and a
 *  tree's controls at once. */
const NARROW_HEADER = 320;

const repo = untrack(() => repoPath);
const tree = untrack(() => workingTree);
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

const compact = $derived(width > 0 && width < NARROW);
const mounted = $derived(
	[conflictedSection, unstagedSection, stagedSection].filter(
		(section) => section !== undefined && section !== null,
	),
);
const expansion = $derived(
	combinedExpansion(mounted.map((section) => section.directoryExpansion())),
);

/** One open section is as tall as its rows, so the closed one follows them. */
const divided = $derived(lists.open.length > 1);
const heights = new SectionHeights(() =>
	divided ? mounted.flatMap((section) => section.extents()) : [],
);

function shareOf(section: Section): number | null {
	return divided && lists[section].open ? heights.of(section) : null;
}

export function filteredFiles(section: Section) {
	return lists[section].matches;
}

export async function focusDraftSummary() {
	await commitForm?.focusDraftSummary();
}

function bulkOffer(section: Section, label: string) {
	const hidden = hiddenIn(lists[section].matches);

	return { name: `${label}${includingHidden(hidden)}`, hides: hidden > 0 };
}

function setFoldersExpanded(expanded: boolean) {
	for (const section of mounted) {
		section.preserveViewportForBulkChange(expanded);
	}
	lists.expansion.setAll(expanded);
}
</script>

{#snippet conflictedActions(count: number)}
	<Button size="sm" variant="success" onclick={() => actions.resolveAll()}>
		{lists.bulkLabel("Resolve", count, "Mark All Resolved")}
	</Button>
{/snippet}

{#snippet unstagedActions(count: number)}
	{@const discard = bulkOffer(
		"unstaged",
		lists.bulkLabel("Discard", count, "Discard all changes"),
	)}
	{@const stage = bulkOffer(
		"unstaged",
		lists.bulkLabel("Stage", count, "Stage all changes"),
	)}
	<Button
		icon
		size="sm"
		variant="danger"
		onclick={() => actions.discardAll()}
		aria-label={discard.name}
		tooltip={discard.name}
	>
		<Trash2 aria-hidden="true" />
	</Button>
	<Button
		size="sm"
		variant="success"
		onclick={() => actions.stageAll()}
		aria-label={stage.name}
		tooltip={stage.hides ? stage.name : undefined}
	>
		{lists.bulkLabel("Stage", count, "Stage All")}
	</Button>
{/snippet}

{#snippet stagedActions(count: number)}
	{@const unstage = bulkOffer(
		"staged",
		lists.bulkLabel("Unstage", count, "Unstage all"),
	)}
	<Button
		size="sm"
		variant="warning"
		onclick={() => actions.unstageAll()}
		aria-label={unstage.name}
		tooltip={unstage.hides ? unstage.name : undefined}
	>
		{lists.bulkLabel("Unstage", count, "Unstage All")}
	</Button>
{/snippet}

<div
	bind:clientWidth={null, (measured) => (width = measured ?? 0)}
	{@attach filterShortcut(() => header?.focusFilter())}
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
			lists,
			actions,
			menus,
			treeMode: treeViewEnabled,
			selected,
			commentTallies,
			snapshots,
			onselect: onfileselect,
		}}
		<StagingHeader
			bind:this={header}
			{repoPath}
			{lists}
			known={tree.known}
			branch={currentBranch}
			branchless={detached && tree.known && operation === null}
			compact={width > 0 && width < NARROW_HEADER}
			treeMode={treeViewEnabled}
			{expansion}
			onsetexpanded={setFoldersExpanded}
			{ontreeviewtoggle}
		/>
		{#if operation?.kind === "rebase"}
			<RebaseHeader rebase={operation} {resolved} />
		{:else if operation}
			<OperationBanner {operation} {stopped} {resolved} />
		{/if}

		<div
			{@attach heights.hold}
			class="flex-1 flex flex-col overflow-hidden min-h-0"
		>
			{#if lists.showsConflicted}
				<StagingSection
					bind:this={conflictedSection}
					{...shared}
					section="conflicted"
					label="Conflicted files"
					compactNoun={compact ? "conflict" : null}
					share={shareOf("conflicted")}
					bulkActions={conflictedActions}
				/>
			{/if}
			{#if lists.showsUnstaged}
				<StagingSection
					bind:this={unstagedSection}
					{...shared}
					section="unstaged"
					label="Unstaged files"
					compactNoun={null}
					share={shareOf("unstaged")}
					bulkActions={unstagedActions}
				/>
			{/if}
			<StagingSection
				bind:this={stagedSection}
				{...shared}
				section="staged"
				label={merging || rebasing ? "Resolved files" : "Staged files"}
				compactNoun={null}
				share={shareOf("staged")}
				bulkActions={stagedActions}
			/>
			{#if !divided}
				<div class="flex-1"></div>
			{/if}
		</div>

		{#if operation?.kind === "rebase"}
			<RebaseFooter
				rebase={operation}
				{stopped}
				{resolved}
				bind:height={rebaseFooterHeight}
			/>
		{:else if merging}
			<MergeFooter {stopped} {resolved} />
		{:else}
			<Splitter variant="bar" fixed data-testid="form-edge" />
			<CommitForm
				{repoPath}
				stagedCount={lists.staged.files.length}
				showStagedCount={lists.query !== ""}
				session={commitFormSession}
				bind:this={commitForm}
			/>
		{/if}
	{/if}
</div>
