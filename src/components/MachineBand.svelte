<script lang="ts">
import {
	machineConnections,
	standing,
} from "../lib/machine-connections.svelte.js";
import { machineOf } from "../lib/path.js";
import Button from "../lib/ui/Button.svelte";
import StatusLine from "../lib/ui/StatusLine.svelte";

interface Props {
	repoPath: string;
}

let { repoPath }: Props = $props();
const connections = machineConnections();

const machine = $derived(machineOf(repoPath));
const lost = $derived(
	machine === null ? null : (connections?.notConnected(machine) ?? null),
);
const stands = $derived(
	machine === null || lost === null ? null : standing(machine, lost),
);

/** A reason the app gives, which reads as the end of "Not connected to delta:",
 *  written as a sentence of its own. */
function asSentence(reason: string): string {
	const opened = reason.charAt(0).toUpperCase() + reason.slice(1);

	return /[.!?…]$/.test(opened) ? opened : `${opened}.`;
}

const BAND = "shrink-0 px-3 py-2 shadow-hairline";
</script>

{#snippet sentence()}
	{stands?.says}
{/snippet}

{#snippet more()}
	{#if lost?.reason}
		<p>{asSentence(lost.reason)}</p>
	{/if}
	<p>{stands?.next}</p>
{/snippet}

{#snippet retry()}
	<Button
		size="sm"
		busy={lost?.trying}
		onclick={() => machine && connections?.retry(machine)}
		>Retry</Button
	>
{/snippet}

<!-- Mounted for a repository on another machine while it is connected too, so
     the status region is in place before the band first says something. -->
{#if machine !== null}
	<section aria-label="Connection to {machine}" class={[stands && BAND]}>
		<StatusLine
			tone={stands?.tone}
			children={stands ? sentence : undefined}
			more={stands ? more : undefined}
			action={stands ? retry : undefined}
		/>
	</section>
{/if}
