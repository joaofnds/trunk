<script lang="ts">
import ExternalLink from "@lucide/svelte/icons/external-link";
import Laptop from "@lucide/svelte/icons/laptop";
import {
	FINE_PRINT,
	type SharingState,
	standing,
	turnOffWarning,
	WHAT_SHARING_DOES,
} from "../lib/sharing.js";
import Button from "../lib/ui/Button.svelte";
import Callout from "../lib/ui/Callout.svelte";
import CommandField from "../lib/ui/CommandField.svelte";
import Disclosure from "../lib/ui/Disclosure.svelte";
import SettingRow from "../lib/ui/SettingRow.svelte";
import SettingsGroup from "../lib/ui/SettingsGroup.svelte";
import StatusDot from "../lib/ui/StatusDot.svelte";
import Switch from "../lib/ui/Switch.svelte";

interface Props {
	/** How sharing stands, or null until it is first read. */
	current: SharingState | null;
	/** Whether a Turn On is under way. */
	turningOn: boolean;
	/** Whether any step is under way, which holds every control. */
	busy: boolean;
	/** Why the last step failed, or what it left. */
	problems: readonly string[];
	onturnon(): void;
	onturnoff(): void;
	onopenloginitems(): void;
	/** Asks for `command` to be copied. */
	oncopy(command: string): void;
}

let {
	current,
	turningOn,
	busy,
	problems,
	onturnon,
	onturnoff,
	onopenloginitems,
	oncopy,
}: Props = $props();

/** Whether the user asked to turn sharing off and has not answered yet. */
let asking = $state(false);

/** The states in which sharing is on, as far as the switch goes. */
const SWITCHED_ON: readonly SharingState["kind"][] = [
	"on",
	"on-not-answering",
	"partly-on",
	"turned-off-in-login-items",
];

function switched(on: boolean) {
	if (on) onturnon();
	else asking = true;
}

function turnOff() {
	asking = false;
	onturnoff();
}
</script>

{#snippet problemNotes()}
	{#each problems as problem}
		<Callout tone="danger">{problem}</Callout>
	{/each}
{/snippet}

{#if current === null}
	{#if problems.length > 0}
		<div class="flex flex-col gap-2">{@render problemNotes()}</div>
	{:else}
		<p role="status" class="text-callout text-text-muted"
			>Reading how sharing stands…</p
		>
	{/if}
{:else}
	{@const read = standing(current, turningOn)}
	{@const on = turningOn || SWITCHED_ON.includes(current.kind)}
	{@const off = current.kind === "off" && !turningOn}
	{@const confirming = asking && current.canTurnOff}
	{@const fixing =
		!turningOn &&
		(current.kind === "on-not-answering" || current.kind === "partly-on")}
	{@const notes =
		confirming ||
		read.blockers.length > 0 ||
		read.command !== null ||
		read.loginItems ||
		fixing ||
		problems.length > 0}
	<div class="flex flex-col gap-4 text-body text-text">
		{#if current.machine}
			<SettingsGroup title="This Mac">
				<SettingRow label={current.machine.name}>
					{#snippet leading()}
						<Laptop size={16} />
					{/snippet}
					{#snippet detail()}
						{#if current.machine?.tailnetName}
							<span class="font-mono">{current.machine.tailnetName}</span>
						{:else}
							Not on a tailnet
						{/if}
					{/snippet}
				</SettingRow>
			</SettingsGroup>
		{/if}

		<SettingsGroup>
			<SettingRow label="Share this Mac's repositories">
				{#snippet detail()}
					{WHAT_SHARING_DOES}
				{/snippet}
				{#snippet control()}
					<Switch
						label="Share this Mac's repositories"
						checked={on}
						{busy}
						disabled={!on && !current.canTurnOn}
						onchange={switched}
					/>
				{/snippet}
			</SettingRow>
			{#if !off}
				<SettingRow label="Status">
					{#snippet detail()}
						<span role="status">{read.sentence}</span>
					{/snippet}
					{#snippet control()}
						<span class="flex items-center gap-2 text-callout text-text-strong"
							><StatusDot tone={turningOn ? "busy" : read.tone} />
							{read.short}{turningOn ? "…" : ""}</span
						>
					{/snippet}
				</SettingRow>
			{/if}
			{#if notes}
				<div class="flex flex-col gap-2 px-3 py-3">
					{#if confirming}
						<Callout tone="warning">
							<span class="font-medium text-text-strong"
								>Turn off sharing?</span
							>
							{turnOffWarning(current)}
							{#snippet action()}
								<Button size="base" onclick={() => (asking = false)}
									>Keep Sharing</Button
								>
								<Button size="base" variant="danger" onclick={turnOff}
									>Turn Off</Button
								>
							{/snippet}
						</Callout>
					{/if}
					{#if read.blockers.length > 0}
						<Callout tone="warning">
							<ul
								aria-label="Why this Mac cannot share"
								class="flex flex-col gap-1"
							>
								{#each read.blockers as blocker}
									<li>{blocker}</li>
								{/each}
							</ul>
						</Callout>
					{:else if read.command}
						{@const command = read.command}
						<Callout tone="warning">
							Run this in a terminal, then come back:
							{#snippet action()}
								<div class="flex min-w-0 flex-1 flex-col">
									<CommandField {command} {oncopy} />
								</div>
							{/snippet}
						</Callout>
					{:else if read.loginItems}
						<Callout tone="warning">
							Turn on Trunk under Allow in the Background.
							{#snippet action()}
								<Button size="base" disabled={busy} onclick={onopenloginitems}
									>Open Login Items <ExternalLink size={12} /></Button
								>
							{/snippet}
						</Callout>
					{/if}
					{#if fixing && current.kind === "on-not-answering"}
						<Callout tone="warning">
							Restarting sharing starts the listener again.
							{#snippet action()}
								<Button
									size="base"
									variant="accent"
									disabled={busy}
									onclick={onturnon}
									>Restart Sharing</Button
								>
							{/snippet}
						</Callout>
					{:else if fixing}
						<Callout tone="warning">
							Finish turning sharing on, or turn it off to clear what is left.
							{#snippet action()}
								<Button
									size="base"
									variant="accent"
									disabled={busy}
									onclick={onturnon}
									>Finish Turning On</Button
								>
								<Button size="base" disabled={busy} onclick={onturnoff}
									>Turn Off</Button
								>
							{/snippet}
						</Callout>
					{/if}
					{@render problemNotes()}
				</div>
			{/if}
		</SettingsGroup>

		<Disclosure label="About sharing">
			<ul class="flex flex-col gap-2">
				{#each FINE_PRINT as line}
					<li>{line}</li>
				{/each}
			</ul>
		</Disclosure>
	</div>
{/if}
