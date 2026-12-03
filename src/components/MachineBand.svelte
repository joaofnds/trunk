<script lang="ts">
import {
	machineConnections,
	notConnectedTo,
} from "../lib/machine-connections.svelte.js";
import { machineOf } from "../lib/path.js";
import Button from "../lib/ui/Button.svelte";

interface Props {
	repoPath: string;
}

let { repoPath }: Props = $props();
const connections = machineConnections();

const machine = $derived(machineOf(repoPath));
const lost = $derived(
	machine === null ? null : (connections?.notConnected(machine) ?? null),
);
</script>

<style>
.machine-band {
	box-shadow:
		inset 0 -1px 0 var(--color-border),
		inset 3px 0 0 var(--color-banner-warning-border);
	background: var(--color-banner-warning-bg);
}
</style>

{#if machine !== null && lost !== null}
	<section
		class="machine-band shrink-0 min-h-banded-lg py-1 px-3 flex items-center gap-2"
		aria-label="Connection to {machine}"
	>
		<div role="status" class="flex-1 min-w-0 flex flex-col text-callout">
			<p class="m-0 text-text">{notConnectedTo(machine)} Reconnecting…</p>
			{#if lost.sshWrote !== null}
				<p class="m-0 font-mono text-text-muted wrap-anywhere">
					{lost.sshWrote}
				</p>
			{/if}
		</div>
		<Button size="sm" onclick={() => connections?.retry(machine)}>Retry</Button>
	</section>
{/if}
