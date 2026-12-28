<script lang="ts">
import { machineConnections } from "../../lib/machines/machine-connections.svelte.js";
import { machineOf } from "../../lib/path.js";
import { inertWhile } from "../../lib/repo/inert-while.js";
import PaneMessage from "../../lib/ui/PaneMessage.svelte";
import MachineBand from "../tabs/MachineBand.svelte";

interface Props {
	repoPath: string;
	tabActive: boolean;
}

const { repoPath, tabActive }: Props = $props();
const connections = machineConnections();
const machine = $derived(machineOf(repoPath));
const stands = $derived(
	machine === null ? null : (connections?.standingOf(machine) ?? null),
);
</script>

<div class="flex min-h-0 flex-1 flex-col" {@attach inertWhile(!tabActive)}>
	<MachineBand {repoPath} />
	<PaneMessage tone={stands?.tone ?? "busy"}>
		{#if machine === null}
			Loading repository…
		{:else if stands}
			This repository opens once {machine} is connected.
		{:else}
			Connecting to {machine}…
		{/if}
	</PaneMessage>
</div>
