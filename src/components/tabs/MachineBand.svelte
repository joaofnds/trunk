<script lang="ts">
import { machineConnections } from "../../lib/machines/machine-connections.svelte.js";
import { unconfirmed } from "../../lib/machines/unconfirmed-writes.svelte.js";
import { machineOf } from "../../lib/path.js";
import Button from "../../lib/ui/Button.svelte";
import type { StatusDotTone } from "../../lib/ui/StatusDot.svelte";
import StatusLine from "../../lib/ui/StatusLine.svelte";

interface Props {
	repoPath: string;
}

let { repoPath }: Props = $props();
const connections = machineConnections();

/** What the band says: the sentence, what it says under it, and the one step it
 *  offers, Retry while the machine cannot be reached and Dismiss for a note
 *  that stays once it can. */
interface Said {
	readonly tone: StatusDotTone;
	readonly says: string;
	/** What it says before what comes next: why the last try at connecting
	 *  failed, as a sentence, when it says, or under a note, that a try asked
	 *  for is under way. */
	readonly reason: string | null;
	readonly next: string;
	readonly offers: "retry" | "dismiss";
}

const machine = $derived(machineOf(repoPath));
const lost = $derived(
	machine === null ? null : (connections?.notConnected(machine) ?? null),
);
const stands = $derived(
	machine === null ? null : (connections?.standingOf(machine) ?? null),
);
const unconfirmedWrite = $derived(
	connections?.unconfirmed.of(repoPath) ?? null,
);
const said = $derived.by((): Said | null => {
	if (machine === null) return null;
	const why = lost?.reason ? asSentence(lost.reason) : null;

	if (unconfirmedWrite !== null) {
		const note = unconfirmed(machine, unconfirmedWrite, stands === null);
		return {
			tone: stands?.tone ?? "attention",
			says: note.says,
			reason: stands?.tone === "busy" ? stands.says : why,
			next: note.next,
			offers: stands === null ? "dismiss" : "retry",
		};
	}
	if (stands === null) return null;

	return {
		tone: stands.tone,
		says: stands.says,
		reason: why,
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

const CONTROLS =
	'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

let region = $state<HTMLElement>();

/** Lets the note go, and hands the keys to the first control after the band
 *  when Dismiss had them, since the button leaves with the note. */
function dismiss() {
	const hadKeys = region?.contains(document.activeElement) ?? false;
	connections?.unconfirmed.dismiss(repoPath);
	if (!hadKeys || !region) return;

	const band = region;
	const next = Array.from(
		document.querySelectorAll<HTMLElement>(CONTROLS),
	).find(
		(control) =>
			!band.contains(control) &&
			band.compareDocumentPosition(control) & Node.DOCUMENT_POSITION_FOLLOWING,
	);
	next?.focus();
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
		<Button size="sm" onclick={dismiss}>Dismiss</Button>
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
	<section
		bind:this={region}
		aria-label="Connection to {machine}"
		class={[said && BAND]}
	>
		<StatusLine
			tone={said?.tone}
			children={said ? sentence : undefined}
			more={said ? more : undefined}
			action={said ? step : undefined}
		/>
	</section>
{/if}
