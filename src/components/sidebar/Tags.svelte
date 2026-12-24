<script lang="ts">
import type { HiddenRefs } from "../../lib/refs/hidden-refs.svelte.js";
import type { ListedRef } from "../../lib/refs/shown-ref.js";
import type { SidebarRefActions } from "../../lib/refs/sidebar-ref-actions.svelte.js";
import BranchSection from "./BranchSection.svelte";
import RefRow from "./RefRow.svelte";

interface Props {
	tags: readonly ListedRef[];
	/** How many there are when the search leaves none out. */
	total: number;
	search: string;
	hidden: HiddenRefs;
	actions: SidebarRefActions;
}

const { tags, total, search, hidden, actions }: Props = $props();

let expanded = $state(false);
</script>

{#if total > 0}
	<BranchSection
		label="Tags"
		count={tags.length}
		filterQuery={search}
		filteredFrom={search ? total : undefined}
		{expanded}
		ontoggle={() => (expanded = !expanded)}
		groupState={hidden.stateOf(tags)}
		ontogglevisibility={() => hidden.toggle(tags)}
	>
		{#each tags as tag (tag.refName)}
			<RefRow ref={tag} {hidden} {actions} />
		{/each}
	</BranchSection>
{/if}
