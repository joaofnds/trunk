<script lang="ts">
import Archive from "@lucide/svelte/icons/archive";
import ArchiveRestore from "@lucide/svelte/icons/archive-restore";
import ArrowUp from "@lucide/svelte/icons/arrow-up";
import GitBranch from "@lucide/svelte/icons/git-branch";
import { type FormValues, typedInto } from "../../lib/form-request.js";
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
const stashing = $derived(isStashing(repoPath));
const popping = $derived(isPopping(repoPath));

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

async function handleBranchCreate(values: FormValues) {
	branchDialogOpen = false;
	await createBranch(repoPath, {
		name: typedInto(values, "name"),
		fromOid: null,
	});
}
</script>

<style>
.toolbar-divider {
	width: 1px;
	height: calc(9 * var(--u) / 2);
	background: var(--color-border);
	flex-shrink: 0;
}
</style>

<div data-tauri-drag-region class="shrink-0 flex items-center gap-2 pl-2 pr-3">
	<div class="flex items-center gap-2">
		<UndoRedoButtons {repoPath} shownHeadOid={tab.shownHead} />
	</div>

	<div class="toolbar-divider"></div>

	<div class="flex items-center gap-2">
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

	<div class="flex items-center gap-2">
		<Button icon onclick={handleBranch} aria-label="Branch" tooltip="Branch">
			<GitBranch size={14} />
		</Button>
		<Button
			icon
			busy={stashing}
			onclick={handleStash}
			aria-label="Stash"
			tooltip={stashing ? "Stashing…" : "Stash"}
		>
			<Archive size={14} />
		</Button>
		<Button
			icon
			busy={popping}
			onclick={handlePop}
			aria-label="Pop"
			tooltip={popping ? "Popping…" : "Pop"}
		>
			<ArchiveRestore size={14} />
		</Button>
	</div>

	<div class="toolbar-divider"></div>

	<div class="flex items-center gap-2">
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
