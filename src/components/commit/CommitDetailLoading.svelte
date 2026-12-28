<script lang="ts">
import { machineConnections } from "../../lib/machines/machine-connections.svelte.js";
import type { CommitSteps } from "../../lib/repo/commit-pager.js";
import { shortOid } from "../../lib/short-oid.js";
import PaneMessage from "../../lib/ui/PaneMessage.svelte";
import CommitDetailToolbar from "./CommitDetailToolbar.svelte";

interface Props {
	oid: string;
	onclose: () => void;
	steps: CommitSteps;
	awaiting: string | null;
}

const { oid, onclose, steps, awaiting }: Props = $props();

const short = $derived(shortOid(oid));
const connections = machineConnections();
const stands = $derived(
	awaiting ? (connections?.standingOf(awaiting) ?? null) : null,
);
</script>

<div
	class="w-full min-w-0 flex flex-col h-full overflow-hidden bg-surface"
	data-testid="commit-detail-pending"
>
	<CommitDetailToolbar {oid} shortOid={short} {onclose} {steps} />
	<PaneMessage tone={stands?.tone ?? "busy"}>
		{#if awaiting === null}
			Loading commit {short}…
		{:else}
			Commit {short} opens once {awaiting} is connected.
		{/if}
	</PaneMessage>
</div>
