<script lang="ts">
import {
	LISTENER_PORT,
	SHARING_PORT,
	type SharingState,
	UNMAP_COMMAND,
} from "../lib/sharing.js";
import Button from "../lib/ui/Button.svelte";

interface Props {
	/** How sharing stands, or null while it is read. */
	state: SharingState | null;
	/** Whether a step is running, which holds every button. */
	busy: boolean;
	/** Why the last step failed, or what it left. */
	problems: readonly string[];
	onturnon(): void;
	onturnoff(): void;
	onopenloginitems(): void;
}

let { state, busy, problems, onturnon, onturnoff, onopenloginitems }: Props =
	$props();

/** Off macOS the section says only that, since nothing else it says holds there. */
const onMac = $derived(state?.kind !== "other-system");

/** Turn On stands in every state on a Mac but On, held disabled where the state
 *  does not offer it, so its reason reads beside it. */
const offersTurnOn = $derived(state !== null && onMac && state.kind !== "on");

const HEADLINES: Record<SharingState["kind"], string> = {
	"other-system": "Sharing is available on macOS",
	unavailable: "This Mac cannot share",
	"blocked-by-mapping": "Another Serve mapping holds the sharing port",
	"blocked-by-squatter": "Another program holds the listener's port",
	"turned-off-in-login-items": "Sharing is turned off in Login Items",
	off: "Sharing is off",
	on: "Sharing is on",
	"on-not-answering": "Sharing is on, and nothing is answering",
	"partly-on": "Sharing is partly on",
};
</script>

{#snippet shownProblems()}
	<ul role="alert" class="flex flex-col gap-1 text-danger break-words">
		{#each problems as problem}
			<li>{problem}</li>
		{/each}
	</ul>
{/snippet}

<section aria-labelledby="sharing-heading" class="flex flex-col gap-2">
	<h4 id="sharing-heading" class="text-callout font-semibold">Sharing</h4>
	{#if onMac}
		<p class="text-text-muted"
			>Lets your other machines signed in to Tailscale with your login open this
			Mac's repositories, with no Trunk window open here.</p
		>
	{/if}
	{#if state === null && problems.length > 0}
		{@render shownProblems()}
	{:else if state === null}
		<p role="status">Reading how sharing stands…</p>
	{:else}
		<p role="status" class="font-medium">{HEADLINES[state.kind]}</p>
		{#if state.reasons.length > 0}
			<ul aria-label="Why this Mac cannot share" class="flex flex-col gap-1">
				{#each state.reasons as reason}
					<li>{reason}</li>
				{/each}
			</ul>
		{/if}
		{#if state.accounts.length > 1}
			<p
				>Accounts that can sign in to this Mac:
				<span class="font-medium">{state.accounts.join(", ")}</span></p
			>
		{/if}
		{#if state.mapping}
			<p class="break-words"
				>Port {SHARING_PORT} is mapped to {state.mapping}. To share, remove that
				mapping with <code class="font-mono">{UNMAP_COMMAND}</code>.</p
			>
		{/if}
		{#if state.squatter}
			<p class="break-words"
				>{state.squatter} listens on port {LISTENER_PORT}. Quit it to share.</p
			>
		{/if}
		{#if state.stopped}
			<p class="break-words">The listener stopped: {state.stopped}</p>
		{/if}
		{#if state.kind === "turned-off-in-login-items"}
			<div class="flex">
				<Button disabled={busy} onclick={onopenloginitems}
					>Open Login Items</Button
				>
			</div>
		{/if}
		{#if offersTurnOn}
			<p class="text-text-muted"
				>Turning on HTTPS for a tailnet publishes its machine names in a public
				certificate log, and Tailscale asks for a certificate for this Mac's
				name if it has none.</p
			>
			<p class="text-text-muted"
				>macOS asks before Trunk reads a repository in Documents, Desktop,
				Downloads or iCloud Drive. With nobody at this Mac to answer, a viewer
				opening one waits or fails.</p
			>
		{/if}
		{#if state.canTurnOff}
			<p class="text-text-muted"
				>Turning sharing off disconnects open viewers, and a push still running
				after 30 seconds is cut.</p
			>
		{/if}
		{#if problems.length > 0}
			{@render shownProblems()}
		{/if}
		{#if offersTurnOn || state.canTurnOff}
			<div class="flex gap-2">
				{#if offersTurnOn}
					<Button
						variant="primary"
						disabled={busy || !state.canTurnOn}
						onclick={onturnon}
						>Turn On</Button
					>
				{/if}
				{#if state.canTurnOff}
					<Button disabled={busy} onclick={onturnoff}>Turn Off</Button>
				{/if}
			</div>
		{/if}
	{/if}
</section>
