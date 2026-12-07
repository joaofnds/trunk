<script lang="ts">
import {
	machineConnections,
	standing,
} from "../lib/machine-connections.svelte.js";
import type { CommitNav } from "../lib/types.js";
import StatusDot from "../lib/ui/StatusDot.svelte";
import CommitDetailToolbar from "./CommitDetailToolbar.svelte";

interface Props {
	oid: string;
	onclose: () => void;
	nav?: CommitNav | null;
	onnavigate?: (oid: string) => void;
	pagerKeys?: boolean;
	/** The machine the commit's read waits for, while it cannot be reached. */
	awaiting?: string | null;
}

let {
	oid,
	onclose,
	nav = null,
	onnavigate,
	pagerKeys = true,
	awaiting = null,
}: Props = $props();

const shortOid = $derived(oid.slice(0, 7));
const connections = machineConnections();
/** How the machine stands, so the sentence carries the band's mark. */
const stands = $derived.by(() => {
	const lost = awaiting && connections?.notConnected(awaiting);

	return awaiting && lost ? standing(awaiting, lost) : null;
});
</script>

<div
	class="w-full min-w-0 flex flex-col h-full overflow-hidden bg-surface"
	data-testid="commit-detail-pending"
>
	<CommitDetailToolbar
		{oid}
		{shortOid}
		{onclose}
		{nav}
		{onnavigate}
		{pagerKeys}
	/>
	<div
		role="status"
		class="flex-1 min-h-0 flex items-center justify-center gap-2 text-text-subtle text-body"
	>
		{#if awaiting === null}
			Loading commit {shortOid}…
		{:else}
			{#if stands}
				<StatusDot tone={stands.tone} />
			{/if}
			<span>Commit {shortOid} opens once {awaiting} answers.</span>
		{/if}
	</div>
</div>
