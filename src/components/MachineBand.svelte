<script lang="ts">
import {
	machineConnections,
	notConnectedTo,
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

const TRIES_AGAIN = "Trunk tries again by itself.";
function needsAChangeOn(machine: string): string {
	return `Trunk keeps trying, but this needs a change on ${machine} or in Tailscale first.`;
}

/** A reason the app gives, which reads as the end of "Not connected to delta:",
 *  written as a sentence of its own. */
function asSentence(reason: string): string {
	const opened = reason.charAt(0).toUpperCase() + reason.slice(1);

	return /[.!?…]$/.test(opened) ? opened : `${opened}.`;
}

const BAND = "shrink-0 px-3 py-2 shadow-hairline";
</script>

{#snippet sentence()}
	{#if lost?.trying}
		Connecting to {machine}…
	{:else if machine !== null}
		{notConnectedTo(machine)}
	{/if}
{/snippet}

{#snippet more()}
	{#if lost?.reason}
		<p>{asSentence(lost.reason)}</p>
	{/if}
	<p
		>{lost?.needsAChange && machine !== null
			? needsAChangeOn(machine)
			: TRIES_AGAIN}</p
	>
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
	<section aria-label="Connection to {machine}" class={[lost && BAND]}>
		<StatusLine
			tone={lost === null
				? undefined
				: lost.trying
					? "busy"
					: lost.needsAChange
						? "fault"
						: "attention"}
			children={lost ? sentence : undefined}
			more={lost ? more : undefined}
			action={lost ? retry : undefined}
		/>
	</section>
{/if}
