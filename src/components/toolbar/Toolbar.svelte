<script lang="ts">
import Archive from "@lucide/svelte/icons/archive";
import ArchiveRestore from "@lucide/svelte/icons/archive-restore";
import ArrowUp from "@lucide/svelte/icons/arrow-up";
import GitBranch from "@lucide/svelte/icons/git-branch";
import { createBranch } from "../../lib/refs/checkout.js";
import { pullCheckedOut, pushCheckedOut } from "../../lib/remote/remote-op.js";
import type { RemoteState } from "../../lib/remote/remote-state.svelte.js";
import {
	isPopping,
	isStashing,
	popLatestStash,
	saveStash,
} from "../../lib/staging/stash-actions.js";
import type { ReviewTone } from "../../lib/types.js";
import Button from "../../lib/ui/Button.svelte";
import InputDialog from "../InputDialog.svelte";
import PullDropdown from "./PullDropdown.svelte";
import ReviewButtons from "./ReviewButtons.svelte";
import UndoRedoButtons from "./UndoRedoButtons.svelte";

interface Props {
	repoPath: string;
	remoteState: RemoteState;
	/** The commit the graph shows as HEAD, or null before it has shown one. */
	shownHeadOid: string | null;
	reviewActive: boolean;
	/** Whether the review panel is on show, and not a diff opened from it. */
	reviewPanelShowing?: boolean;
	/** Hides review threads in the graph and the diff. The review panel keeps
	 *  them. */
	reviewThreadsHidden?: boolean;
	/** The comments in the view on show. */
	viewCommentCount?: number;
	/** The comments in the whole review. */
	reviewCommentCount?: number;
	viewCommentTone?: ReviewTone | null;
	reviewCommentTone?: ReviewTone | null;
	onreviewthreadshiddenchange?: (hidden: boolean) => void;
}

let {
	repoPath,
	remoteState,
	shownHeadOid,
	reviewActive,
	reviewPanelShowing = true,
	reviewThreadsHidden = false,
	viewCommentCount = 0,
	reviewCommentCount = 0,
	viewCommentTone = null,
	reviewCommentTone = null,
	onreviewthreadshiddenchange,
}: Props = $props();
const pushing = $derived(
	remoteState.isRunning && remoteState.lastOp === "push",
);

let branchDialogOpen = $state(false);

function handlePull() {
	void pullCheckedOut(remoteState, repoPath);
}

function handlePush() {
	void pushCheckedOut(remoteState, repoPath);
}

function handleStash() {
	void saveStash(repoPath, "");
}

function handlePop() {
	void popLatestStash(repoPath);
}

function handleBranch() {
	branchDialogOpen = true;
}

async function handleBranchCreate(values: Record<string, string>) {
	branchDialogOpen = false;
	const name = values.name?.trim();
	if (!name) return;

	await createBranch(repoPath, { name });
}
</script>

<style>
.toolbar {
	flex-shrink: 0;
	display: flex;
	align-items: center;
	gap: var(--space-2);
	padding: 0 var(--space-3) 0 var(--space-2);
}

.toolbar-group {
	display: flex;
	align-items: center;
	gap: var(--space-2);
}

.toolbar-divider {
	width: 1px;
	height: calc(9 * var(--u) / 2);
	background: var(--color-border);
	flex-shrink: 0;
}
</style>

<div data-tauri-drag-region class="toolbar">
	<div class="toolbar-group">
		<UndoRedoButtons {repoPath} {shownHeadOid} />
	</div>

	<div class="toolbar-divider"></div>

	<div class="toolbar-group">
		<PullDropdown
			{repoPath}
			disabled={remoteState.isRunning}
			{remoteState}
			onpull={handlePull}
		/>
		<Button
			icon
			busy={pushing}
			disabled={remoteState.isRunning && !pushing}
			onclick={handlePush}
			aria-label="Push"
			tooltip={pushing ? "Pushing…" : "Push"}
		>
			<ArrowUp size={14} />
		</Button>
	</div>

	<div class="toolbar-divider"></div>

	<div class="toolbar-group">
		<Button icon onclick={handleBranch} aria-label="Branch" tooltip="Branch">
			<GitBranch size={14} />
		</Button>
		<Button
			icon
			disabled={isStashing(repoPath)}
			onclick={handleStash}
			aria-label="Stash"
			tooltip="Stash"
		>
			<Archive size={14} />
		</Button>
		<Button
			icon
			disabled={isPopping(repoPath)}
			onclick={handlePop}
			aria-label="Pop"
			tooltip="Pop"
		>
			<ArchiveRestore size={14} />
		</Button>
	</div>

	<div class="toolbar-divider"></div>

	<div class="toolbar-group">
		<ReviewButtons
			{reviewActive}
			{reviewPanelShowing}
			{reviewThreadsHidden}
			{viewCommentCount}
			{reviewCommentCount}
			{viewCommentTone}
			{reviewCommentTone}
			{onreviewthreadshiddenchange}
		/>
	</div>
</div>

{#if branchDialogOpen}
	<InputDialog
		title="Create Branch"
		confirmLabel="Create branch"
		fields={[
			{
				key: "name",
				label: "Branch name",
				placeholder: "feature/my-branch",
				required: true,
			},
		]}
		onsubmit={handleBranchCreate}
		oncancel={() => (branchDialogOpen = false)}
	/>
{/if}
