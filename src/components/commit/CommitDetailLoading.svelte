<script lang="ts">
import { machineConnections } from "../../lib/machines/machine-connections.svelte.js";
import type { CommitPager } from "../../lib/repo/commit-pager.js";
import { shortOid } from "../../lib/short-oid.js";
import StatusDot from "../../lib/ui/StatusDot.svelte";
import CommitDetailToolbar from "./CommitDetailToolbar.svelte";

interface Props {
	oid: string;
	onclose: () => void;
	pager: CommitPager | null;
	onnavigate: (oid: string) => void;
	pagerKeys: boolean;
	/** The machine the commit's read waits for, while it cannot be reached. */
	awaiting: string | null;
}

let { oid, onclose, pager, onnavigate, pagerKeys, awaiting }: Props = $props();

const short = $derived(shortOid(oid));
const connections = machineConnections();
/** How the machine stands, so the sentence carries the band's mark. */
const stands = $derived(
	awaiting ? (connections?.standingOf(awaiting) ?? null) : null,
);
</script>

<div
	class="w-full min-w-0 flex flex-col h-full overflow-hidden bg-surface"
	data-testid="commit-detail-pending"
>
	<CommitDetailToolbar
		{oid}
		shortOid={short}
		{onclose}
		{pager}
		stepFrom={pager}
		{onnavigate}
		{pagerKeys}
	/>
	<div
		role="status"
		class="flex-1 min-h-0 flex items-center justify-center gap-2 text-text-subtle text-body"
	>
		{#if awaiting === null}
			Loading commit {short}…
		{:else}
			{#if stands}
				<StatusDot tone={stands.tone} />
			{/if}
			<span>Commit {short} opens once {awaiting} answers.</span>
		{/if}
	</div>
</div>
