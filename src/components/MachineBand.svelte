<script lang="ts">
import {
	machineConnections,
	standing,
	unconfirmed,
} from "../lib/machine-connections.svelte.js";
import { machineOf } from "../lib/path.js";
import Button from "../lib/ui/Button.svelte";
import type { StatusDotTone } from "../lib/ui/StatusDot.svelte";
import StatusLine from "../lib/ui/StatusLine.svelte";

interface Props {
	repoPath: string;
}

let { repoPath }: Props = $props();
const connections = machineConnections();

/** What the band says: the sentence, what it says under it, and the one step it
 *  offers, Retry while the machine cannot be reached and Dismiss for a note
 *  that stays once it can. */
interface Said {
	tone: StatusDotTone;
	says: string;
	/** Why the last try at connecting failed, as a sentence, when it says. */
	reason: string | null;
	next: string;
	offers: "retry" | "dismiss";
}

const machine = $derived(machineOf(repoPath));
const lost = $derived(
	machine === null ? null : (connections?.notConnected(machine) ?? null),
);
const unconfirmedWrite = $derived(
	connections?.unconfirmedWrite(repoPath) ?? null,
);
const said = $derived.by((): Said | null => {
	if (machine === null) return null;
	const stands = lost === null ? null : standing(machine, lost);

	if (unconfirmedWrite !== null) {
		const note = unconfirmed(machine, unconfirmedWrite, stands === null);
		return {
			tone: stands?.tone ?? "attention",
			says: note.says,
			reason: null,
			next: note.next,
			offers: stands === null ? "dismiss" : "retry",
		};
	}
	if (stands === null) return null;

	return {
		tone: stands.tone,
		says: stands.says,
		reason: lost?.reason ? asSentence(lost.reason) : null,
		next: stands.next,
		offers: "retry",
	};
});

/** A reason the app gives, which reads as the end of "Not connected to delta:",
 *  written as a sentence of its own. */
function asSentence(reason: string): string {
	const opened = reason.charAt(0).toUpperCase() + reason.slice(1);

	return /[.!?…]$/.test(opened) ? opened : `${opened}.`;
}

const BAND = "shrink-0 px-3 py-2 shadow-hairline";
</script>

{#snippet sentence()}
	{said?.says}
{/snippet}

{#snippet more()}
	{#if said?.reason}
		<p>{said.reason}</p>
	{/if}
	<p>{said?.next}</p>
{/snippet}

{#snippet step()}
	{#if said?.offers === "dismiss"}
		<Button size="sm" onclick={() => connections?.dismissUnconfirmed(repoPath)}
			>Dismiss</Button
		>
	{:else}
		<Button
			size="sm"
			busy={lost?.trying}
			onclick={() => machine && connections?.retry(machine)}
			>Retry</Button
		>
	{/if}
{/snippet}

<!-- Mounted for a repository on another machine while it is connected too, so
     the status region is in place before the band first says something. -->
{#if machine !== null}
	<section aria-label="Connection to {machine}" class={[said && BAND]}>
		<StatusLine
			tone={said?.tone}
			children={said ? sentence : undefined}
			more={said ? more : undefined}
			action={said ? step : undefined}
		/>
	</section>
{/if}
