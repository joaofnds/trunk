<script lang="ts">
import type { StashEntry } from "../../lib/command-replies.js";
import type { HiddenRefs } from "../../lib/refs/hidden-refs.svelte.js";
import { isStashing, saveStash } from "../../lib/staging/stash-actions.js";
import Button from "../../lib/ui/Button.svelte";
import TextField from "../../lib/ui/TextField.svelte";
import { registerUpdateBlocker } from "../../lib/updates/updates-context.js";
import BranchSection from "./BranchSection.svelte";
import StashRow from "./StashRow.svelte";

interface Props {
	repoPath: string;
	stashes: readonly StashEntry[];
	/** How many there are when the search leaves none out. */
	total: number;
	search: string;
	hidden: HiddenRefs;
	ongoto: (oid: string) => void;
	/** Runs once a stash has been made, applied or dropped. */
	onchanged: () => Promise<void>;
}

const { repoPath, stashes, total, search, hidden, ongoto, onchanged }: Props =
	$props();

let expanded = $state(false);
let creating = $state(false);
let newName = $state("");

function toggleForm() {
	creating = !creating;
	newName = "";
	expanded = true;
}

async function save() {
	const saved = await saveStash(repoPath, { message: newName.trim() });
	if (!saved) return;

	creating = false;
	newName = "";
	await onchanged();
}

registerUpdateBlocker(() =>
	creating ? "Make or cancel the new stash before restarting." : null,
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
	showCreateButton={true}
	createLabel="Create new stash"
	oncreate={toggleForm}
>
	{#if creating}
		<div class="flex gap-1 px-2 py-1">
			<TextField
				size="sm"
				placeholder="Stash name (optional)"
				bind:value={newName}
				onkeydown={({ key }) => key === "Enter" && save()}
				readonly={isStashing(repoPath)}
			/>
			<Button
				size="sm"
				variant="primary"
				onclick={save}
				busy={isStashing(repoPath)}
			>
				Stash
			</Button>
		</div>
	{/if}
	{#each stashes as stash (stash.index)}
		<StashRow {repoPath} {stash} {hidden} {ongoto} {onchanged} />
	{/each}
</BranchSection>
