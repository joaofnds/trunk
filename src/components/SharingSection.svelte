<script lang="ts">
import {
	aboutSharing,
	failed,
	type SharingRun,
	type SharingState,
	type Standing,
	standing,
	type Trouble,
	WHAT_SHARING_DOES,
} from "../lib/sharing.js";
import Button from "../lib/ui/Button.svelte";
import CommandField from "../lib/ui/CommandField.svelte";
import Disclosure from "../lib/ui/Disclosure.svelte";
import SettingRow from "../lib/ui/SettingRow.svelte";
import SettingsGroup from "../lib/ui/SettingsGroup.svelte";
import StatusLine from "../lib/ui/StatusLine.svelte";
import Switch from "../lib/ui/Switch.svelte";

interface Props {
	/** How sharing stands, or null until it is first read. */
	current: SharingState | null;
	/** Whether a Turn On is under way. */
	turningOn: boolean;
	/** Whether any step is under way, which holds every control. */
	busy: boolean;
	/** The last step, when it failed. */
	trouble: Trouble | null;
	onread(): void;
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
	trouble,
	onread,
	onturnon,
	onturnoff,
	onopenloginitems,
	oncopy,
}: Props = $props();

const LABEL = "Share this Mac's repositories";

/** Whether sharing is off and nothing is under way, which shows no status. */
const off = $derived(current?.kind === "off" && !turningOn);
/** What the status says: the step that failed, or how sharing stands. */
const says: Standing | null = $derived(
	trouble
		? failed(trouble)
		: current === null
			? null
			: standing(current, turningOn),
);

/** Run what the status's fix offers. */
function run(runs: SharingRun) {
	switch (runs) {
		case "read":
			return onread();
		case "turn-on":
			return onturnon();
		case "turn-off":
			return onturnoff();
		case "open-login-items":
			return onopenloginitems();
		case "copy-command":
			if (says?.command) oncopy(says.command);
	}
}
</script>

{#snippet fixAction()}
	{#if says?.fix}
		{@const fix = says.fix}
		<Button
			size="sm"
			disabled={busy && fix.runs !== "copy-command"}
			onclick={() => run(fix.runs)}
			>{fix.label}</Button
		>
	{/if}
{/snippet}

{#snippet moreLines()}
	{#if says && says.reasons.length > 0}
		<ul aria-label="Why this Mac cannot share" class="flex flex-col gap-1">
			{#each says.reasons as reason}
				<li class="wrap-anywhere">{reason}</li>
			{/each}
		</ul>
	{/if}
	{#if says && says.details.length > 0}
		<Disclosure label="Details">
			<div class="flex flex-col gap-2">
				{#each says.details as detail}
					<p class="wrap-anywhere">{detail}</p>
				{/each}
				{#if says.command}
					<CommandField command={says.command} {oncopy} />
				{/if}
			</div>
		</Disclosure>
	{/if}
{/snippet}

{#snippet status()}
	{#if says}
		<StatusLine
			tone={says.tone}
			more={says.reasons.length > 0 || says.details.length > 0
				? moreLines
				: undefined}
			action={says.fix ? fixAction : undefined}
			>{says.sentence}</StatusLine
		>
	{/if}
{/snippet}

{#snippet whatItDoes()}
	{WHAT_SHARING_DOES}
{/snippet}

{#if current === null}
	{#if says}
		{@render status()}
	{:else}
		<p role="status" class="text-callout text-text-muted"
			>Reading how sharing stands…</p
		>
	{/if}
{:else if current.kind === "other-system"}
	<p role="status" class="text-callout text-text-muted"
		>{standing(current, false).sentence}</p
	>
{:else}
	{@const on = turningOn || current.canTurnOff}
	<div class="flex flex-col gap-4">
		<SettingsGroup>
			<SettingRow
				label={LABEL}
				detail={off ? whatItDoes : undefined}
				status={off && !trouble ? undefined : status}
			>
				{#snippet control()}
					<Switch
						label={LABEL}
						checked={on}
						{busy}
						disabled={!on && !current.canTurnOn}
						onchange={(asked) => (asked ? onturnon() : onturnoff())}
					/>
				{/snippet}
			</SettingRow>
		</SettingsGroup>

		<Disclosure label="About sharing">
			<ul class="flex flex-col gap-2">
				{#each aboutSharing(current) as line}
					<li>{line}</li>
				{/each}
			</ul>
		</Disclosure>
	</div>
{/if}
