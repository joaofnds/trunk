<script lang="ts">
import type { HiddenRefs } from "../../lib/refs/hidden-refs.svelte.js";
import { byRemote, type RemoteBranch } from "../../lib/refs/ref-list.js";
import type { SidebarRefActions } from "../../lib/refs/sidebar-ref-actions.svelte.js";
import BranchSection from "./BranchSection.svelte";
import RefRow from "./RefRow.svelte";
import RemoteGroup from "./RemoteGroup.svelte";

interface Props {
	branches: readonly RemoteBranch[];
	/** How many there are when the search leaves none out. */
	total: number;
	search: string;
	hidden: HiddenRefs;
	actions: SidebarRefActions;
}

const { branches, total, search, hidden, actions }: Props = $props();

let expanded = $state(false);
const groups = $derived(byRemote(branches));
</script>

{#if total > 0}
	<BranchSection
		label="Remote"
		count={branches.length}
		filterQuery={search}
		filteredFrom={search ? total : undefined}
		{expanded}
		ontoggle={() => (expanded = !expanded)}
		groupState={hidden.stateOf(branches)}
		ontogglevisibility={() => hidden.toggle(branches)}
	>
		{#each groups as [remote, members] (remote)}
			<RemoteGroup
				name={remote ?? "unknown"}
				filtered={search !== ""}
				groupState={hidden.stateOf(members)}
				ontogglevisibility={() => hidden.toggle(members)}
			>
				{#each members as branch (branch.refName)}
					<div class="pl-3 overflow-hidden">
						<RefRow
							ref={branch}
							name={branch.nameInRemote}
							{hidden}
							{actions}
						/>
					</div>
				{/each}
			</RemoteGroup>
		{/each}
	</BranchSection>
{/if}
