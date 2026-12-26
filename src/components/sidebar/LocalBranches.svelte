<script lang="ts">
import type { HiddenRefs } from "../../lib/refs/hidden-refs.svelte.js";
import type { LocalBranch } from "../../lib/refs/ref-list.js";
import type { SidebarRefActions } from "../../lib/refs/sidebar-ref-actions.svelte.js";
import { registerUpdateBlocker } from "../../lib/updates/updates-context.js";
import BranchSection from "./BranchSection.svelte";
import CreateForm from "./CreateForm.svelte";
import RefRow from "./RefRow.svelte";

interface Props {
	branches: readonly LocalBranch[];
	total: number;
	search: string;
	loading: boolean;
	hidden: HiddenRefs;
	actions: SidebarRefActions;
}

const { branches, total, search, loading, hidden, actions }: Props = $props();

let expanded = $state(true);
let naming = $state(false);
let creating = $state(false);
let form = $state<ReturnType<typeof CreateForm>>();

function startNaming() {
	expanded = true;
	naming = true;
	form?.focus();
}

function stopNaming() {
	naming = false;
}

async function create(name: string) {
	creating = true;
	const created = await actions.createBranch(name);
	creating = false;

	if (created) stopNaming();
}

registerUpdateBlocker(() =>
	naming ? "Create or cancel the new branch before restarting." : null,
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
		create={{ label: "Create new branch", start: startNaming }}
		groupState={hidden.stateOf(branches)}
		ontogglevisibility={branches.some(({ isHead }) => !isHead)
			? () => hidden.toggle(branches)
			: undefined}
	>
		{#if naming}
			<CreateForm
				bind:this={form}
				label="New branch name"
				placeholder="New branch name"
				submitLabel="Create"
				required
				busy={creating}
				oncreate={create}
				oncancel={stopNaming}
			/>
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
