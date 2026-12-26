<script lang="ts">
import type { StashEntry } from "../../lib/command-replies.js";
import type { HiddenRefs } from "../../lib/refs/hidden-refs.svelte.js";
import { isStashing, saveStash } from "../../lib/staging/stash-actions.js";
import { registerUpdateBlocker } from "../../lib/updates/updates-context.js";
import BranchSection from "./BranchSection.svelte";
import CreateForm from "./CreateForm.svelte";
import StashRow from "./StashRow.svelte";

interface Props {
	repoPath: string;
	stashes: readonly StashEntry[];
	total: number;
	search: string;
	hidden: HiddenRefs;
	ongoto: (oid: string) => void;
}

const { repoPath, stashes, total, search, hidden, ongoto }: Props = $props();

let expanded = $state(false);
let naming = $state(false);

function toggleNaming() {
	naming = !naming;
	expanded = true;
}

function stopNaming() {
	naming = false;
}

async function save(message: string) {
	const saved = await saveStash(repoPath, { message });
	if (saved) stopNaming();
}

registerUpdateBlocker(() =>
	naming ? "Make or cancel the new stash before restarting." : null,
);
</script>

<BranchSection
	label="Stashes"
	count={stashes.length}
	filterQuery={search}
	filteredFrom={search ? total : undefined}
	{expanded}
	ontoggle={() => (expanded = !expanded)}
	groupState={hidden.stateOfStashes(stashes)}
	ontogglevisibility={() => hidden.toggleStashes(stashes)}
	create={{ label: "Create new stash", start: toggleNaming }}
>
	{#if naming}
		<CreateForm
			label="Stash name"
			placeholder="Stash name (optional)"
			submitLabel="Stash"
			busy={isStashing(repoPath)}
			oncreate={save}
			oncancel={stopNaming}
		/>
	{/if}
	{#each stashes as stash (stash.index)}
		<StashRow {repoPath} {stash} {hidden} {ongoto} />
	{/each}
</BranchSection>
