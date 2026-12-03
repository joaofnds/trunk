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
.machine-status {
	box-shadow: inset 0 0 0 1px var(--color-banner-warning-border);
	background: var(--color-banner-warning-bg);
}
</style>

{#if machine !== null && lost !== null}
	<section
		class="machine-status min-w-0 h-control-base pl-3 pr-1 flex items-center gap-2 rounded text-callout"
		aria-label="Connection to {machine}"
	>
		<div role="status" class="min-w-0 flex items-baseline gap-2">
			<p class="m-0 shrink-0 text-text"
				>{notConnectedTo(machine)} Reconnecting…</p
			>
			{#if lost.reason !== null}
				<p class="m-0 min-w-0 truncate text-text-muted" title={lost.reason}>
					{lost.reason}
				</p>
			{/if}
		</div>
		<Button size="xs" onclick={() => connections?.retry(machine)}>Retry</Button>
	</section>
{/if}
