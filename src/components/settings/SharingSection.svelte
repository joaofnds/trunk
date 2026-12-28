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
	current: SharingState | null;
	underway: SharingStep | null;
	trouble: Trouble | null;
	onstep(step: SharingStep): void;
	oncopy(command: string): void;
}

const { current, underway, trouble, onstep, oncopy }: Props = $props();

const LABEL = "Share this Mac's repositories";
const AFTER_A_WAIT = "animate-appear-late";

const busy = $derived(underway !== null);
const off = $derived(current?.sharing.kind === "off" && underway === null);
const says: SharingStanding | null = $derived.by(() => {
	if (trouble) return failed(trouble);

	if (off) return null;

	return standing(current, underway);
});

function switchedOn(state: SharingState): boolean {
	if (underway === "turn-on") return true;

	if (underway === "turn-off") return false;

	return state.canTurnOff;
}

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

{#if current === null || current.sharing.kind === "other-system"}
	<div class={[says?.tone === "busy" && AFTER_A_WAIT]}>{@render status()}</div>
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
