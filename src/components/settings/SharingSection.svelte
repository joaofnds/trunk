<script lang="ts">
import type { SharingState } from "../../lib/command-replies.js";
import {
	aboutSharing,
	failed,
	type SharingFix,
	type SharingStanding,
	type SharingStep,
	standing,
	type Trouble,
	WHAT_SHARING_DOES,
} from "../../lib/machines/sharing.js";
import Button from "../../lib/ui/Button.svelte";
import Disclosure from "../../lib/ui/Disclosure.svelte";
import SettingRow from "../../lib/ui/SettingRow.svelte";
import SettingsGroup from "../../lib/ui/SettingsGroup.svelte";
import StatusLine from "../../lib/ui/StatusLine.svelte";
import Switch from "../../lib/ui/Switch.svelte";

interface Props {
	/** How sharing stands, or null until it is first read. */
	current: SharingState | null;
	/** The step under way, which holds every control, or null. */
	underway: SharingStep | null;
	/** The last step, when it failed. */
	trouble: Trouble | null;
	/** Asks for `step` to be taken. */
	onstep(step: SharingStep): void;
	/** Asks for `command` to be copied. */
	oncopy(command: string): void;
}

let { current, underway, trouble, onstep, oncopy }: Props = $props();

const LABEL = "Share this Mac's repositories";

const busy = $derived(underway !== null);
/** Whether sharing is off and nothing is under way, which shows no status. */
const off = $derived(current?.kind === "off" && underway === null);
/** What the status says: the step that failed, or how sharing stands, or
 *  nothing while sharing is off and nothing is under way. */
const says: SharingStanding | null = $derived.by(() => {
	if (trouble) return failed(trouble);
	if (current === null || off) return null;

	return standing(current, underway);
});

/** Whether the switch shows sharing on: where a Turn On or a Turn Off under way
 *  is taking it, or else whether any of it is in place. */
function switchedOn(state: SharingState): boolean {
	if (underway === "turn-on") return true;
	if (underway === "turn-off") return false;

	return state.canTurnOff;
}

/** Take what `fix` offers. */
function take(fix: SharingFix) {
	if (fix.runs === "copy-command") oncopy(fix.command);
	else onstep(fix.runs);
}
</script>

{#snippet fixAction()}
	{#if says?.fix}
		{@const fix = says.fix}
		<Button
			size="sm"
			busy={underway === fix.runs}
			disabled={busy && underway !== fix.runs && fix.runs !== "copy-command"}
			onclick={() => take(fix)}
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
				{#if says.fix?.runs === "copy-command"}
					<code class="font-mono text-small text-text wrap-anywhere"
						>{says.fix.command}</code
					>
				{/if}
			</div>
		</Disclosure>
	{/if}
{/snippet}

{#snippet sentence()}
	{says?.sentence}
{/snippet}

<!-- Mounted while the section shows sharing, so its status region is there
     before it has anything to say. -->
{#snippet status()}
	<StatusLine
		tone={says?.tone}
		more={says && (says.reasons.length > 0 || says.details.length > 0)
			? moreLines
			: undefined}
		action={says?.fix ? fixAction : undefined}
		children={says ? sentence : undefined}
	/>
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
		>{standing(current, null).sentence}</p
	>
{:else}
	{@const on = switchedOn(current)}
	<div class="flex flex-col gap-4">
		<SettingsGroup>
			<SettingRow label={LABEL} detail={says ? undefined : whatItDoes} {status}>
				{#snippet control()}
					<Switch
						label={LABEL}
						checked={on}
						{busy}
						disabled={!current.canTurnOn && !current.canTurnOff}
						onchange={(asked) => onstep(asked ? "turn-on" : "turn-off")}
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
