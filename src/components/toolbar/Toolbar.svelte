<script lang="ts">
import Archive from "@lucide/svelte/icons/archive";
import ArchiveRestore from "@lucide/svelte/icons/archive-restore";
import ArrowUp from "@lucide/svelte/icons/arrow-up";
import GitBranch from "@lucide/svelte/icons/git-branch";
import { createBranch } from "../../lib/refs/checkout.js";
import type { WindowReview } from "../../lib/review/window-review.svelte.js";
import {
	isPopping,
	isStashing,
	popLatestStash,
	saveStash,
} from "../../lib/staging/stash-actions.js";
import type { TabState } from "../../lib/tabs/tab-states.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import InputDialog from "../InputDialog.svelte";
import PullDropdown from "./PullDropdown.svelte";
import ReviewButtons from "./ReviewButtons.svelte";
import UndoRedoButtons from "./UndoRedoButtons.svelte";

interface Props {
	repoPath: string;
	tab: TabState;
	review: WindowReview;
}

const { repoPath, tab, review }: Props = $props();
const remoteState = $derived(tab.remoteState);
const pushing = $derived(remoteState.running === "push");

let branchDialogOpen = $state(false);

function handlePull() {
	void remoteState.pull(repoPath);
}

function handlePush() {
	void remoteState.push(repoPath);
}

function handleStash() {
	void saveStash(repoPath, { message: "" });
}

function handlePop() {
	void popLatestStash(repoPath);
}

function handleBranch() {
	branchDialogOpen = true;
}

async function handleBranchCreate(values: Readonly<Record<string, string>>) {
	branchDialogOpen = false;
	const name = values.name?.trim();
	if (!name) return;

	await createBranch(repoPath, { name, fromOid: null });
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
		<UndoRedoButtons {repoPath} shownHeadOid={tab.shownHead} />
	</div>

	<div class="toolbar-divider"></div>

	<div class="toolbar-group">
		<PullDropdown
			{repoPath}
			disabled={remoteState.running !== null}
			{remoteState}
			onpull={handlePull}
		/>
		<Button
			icon
			busy={pushing}
			disabled={remoteState.running !== null && !pushing}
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
		<ReviewButtons {review} comments={tab.commentCounts} />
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
