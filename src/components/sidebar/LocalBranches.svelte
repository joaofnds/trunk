<script lang="ts">
import { copySha } from "../../lib/clipboard.js";
import { popupMenu } from "../../lib/native-menu.js";
import type { HiddenRefs } from "../../lib/refs/hidden-refs.svelte.js";
import type { LocalBranch } from "../../lib/refs/ref-list.js";
import type { SidebarRefActions } from "../../lib/refs/sidebar-ref-actions.svelte.js";
import { shortOid } from "../../lib/short-oid.js";
import { registerUpdateBlocker } from "../../lib/updates/updates-context.js";
import BranchRow from "./BranchRow.svelte";
import BranchSection from "./BranchSection.svelte";
import CreateForm from "./CreateForm.svelte";
import RefRow from "./RefRow.svelte";

interface Props {
	detachedHead: string | null;
	branches: readonly LocalBranch[];
	total: number;
	search: string;
	loading: boolean;
	hidden: HiddenRefs;
	actions: SidebarRefActions;
}

const {
	detachedHead,
	branches,
	total,
	search,
	loading,
	hidden,
	actions,
}: Props = $props();

let expanded = $state(true);
let naming = $state(false);
let creating = $state(false);
let refusal = $state("");
let form = $state<ReturnType<typeof CreateForm>>();

function startNaming() {
	expanded = true;
	naming = true;
	form?.focus();
}

function stopNaming() {
	naming = false;
	refusal = "";
}

async function create(name: string) {
	creating = true;
	refusal = "";
	const outcome = await actions.createBranch(name);
	creating = false;

	if (typeof outcome !== "string") refusal = outcome.reason;
	else if (outcome === "checked-out") stopNaming();
}

function openHeadMenu(oid: string, opener: MouseEvent) {
	void popupMenu(
		[
			[{ text: "Create Branch…", action: startNaming }],
			[{ text: "Copy SHA", action: () => copySha(oid) }],
		],
		opener,
	);
}

registerUpdateBlocker(() =>
	naming ? "Create or cancel the new branch before restarting." : null,
);
</script>

{#if loading || total > 0 || detachedHead}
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
				{refusal}
				oncreate={create}
				oncancel={stopNaming}
			/>
		{/if}
		{#if detachedHead}
			<BranchRow
				name="Detached at {shortOid(detachedHead)}"
				kind="branch"
				isHead
				isLoading={false}
				ahead={0}
				behind={0}
				onclick={() => actions.goTo(detachedHead)}
				ondblclick={undefined}
				oncontextmenu={(event) => openHeadMenu(detachedHead, event)}
				hidden={false}
				ontogglevisibility={undefined}
			/>
		{/if}
		{#each branches as branch (branch.refName)}
			<RefRow
				ref={branch}
				ahead={branch.ahead}
				behind={branch.behind}
				{hidden}
				{actions}
			/>
		{/each}
	</BranchSection>
{/if}
