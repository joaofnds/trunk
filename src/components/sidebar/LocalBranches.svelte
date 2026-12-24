<script lang="ts">
import type { HiddenRefs } from "../../lib/refs/hidden-refs.svelte.js";
import type { LocalBranch } from "../../lib/refs/ref-list.js";
import type { SidebarRefActions } from "../../lib/refs/sidebar-ref-actions.svelte.js";
import TextField from "../../lib/ui/TextField.svelte";
import { registerUpdateBlocker } from "../../lib/updates/updates-context.js";
import BranchSection from "./BranchSection.svelte";
import RefRow from "./RefRow.svelte";

interface Props {
	branches: readonly LocalBranch[];
	/** How many there are when the search leaves none out. */
	total: number;
	search: string;
	loading: boolean;
	hidden: HiddenRefs;
	actions: SidebarRefActions;
}

const { branches, total, search, loading, hidden, actions }: Props = $props();

let expanded = $state(true);
let creating = $state(false);
let newName = $state("");
let nameField = $state<HTMLInputElement | null>(null);

function startCreating() {
	expanded = true;
	creating = true;
	nameField?.focus();
}

function stopCreating() {
	creating = false;
	newName = "";
}

/** A refused name stays in the field, since nothing was written. */
async function create() {
	const name = newName.trim();
	if (!name) return;

	const created = await actions.createBranch(name);
	if (created) stopCreating();
}

function onNameKeydown({ key }: KeyboardEvent) {
	if (key === "Enter") void create();
	if (key === "Escape") stopCreating();
}

registerUpdateBlocker(() =>
	creating ? "Create or cancel the new branch before restarting." : null,
);
</script>

{#if loading || total > 0}
	<BranchSection
		label="Local"
		count={branches.length}
		filterQuery={search}
		filteredFrom={search ? total : undefined}
		{expanded}
		ontoggle={() => (expanded = !expanded)}
		showCreateButton={true}
		oncreate={startCreating}
		groupState={hidden.stateOf(branches)}
		ontogglevisibility={branches.some(({ isHead }) => !isHead)
			? () => hidden.toggle(branches)
			: undefined}
	>
		{#if creating}
			<div class="py-1 px-2">
				<TextField
					data-testid="branch-create-input"
					size="lg"
					placeholder="New branch name"
					bind:value={newName}
					bind:ref={nameField}
					{@attach (field) => field.focus()}
					onkeydown={onNameKeydown}
				/>
			</div>
		{/if}
		{#each branches as branch (branch.refName)}
			<RefRow
				ref={branch}
				refused={actions.isRefused(branch)}
				ahead={branch.ahead}
				behind={branch.behind}
				{hidden}
				{actions}
			/>
		{/each}
	</BranchSection>
{/if}
