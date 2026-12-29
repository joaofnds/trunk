<script lang="ts">
import ArrowLeft from "@lucide/svelte/icons/arrow-left";
import Eye from "@lucide/svelte/icons/eye";
import EyeOff from "@lucide/svelte/icons/eye-off";
import {
	ariaShortcut,
	shortcutLabel,
	shortcutModifier,
} from "../../lib/keyboard.js";
import { getMinuteClock } from "../../lib/minute-clock.svelte.js";
import { RecentPicker } from "../../lib/picker/recent-picker.svelte.js";
import { pickerKeyAction } from "../../lib/picker/recent-picker-keys.js";
import type { RecentRepo } from "../../lib/picker/recent-repos.js";
import type { LoadedPreference } from "../../lib/settings/loaded-preference.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import Dialog from "../../lib/ui/Dialog.svelte";
import KeyLegend from "../../lib/ui/KeyLegend.svelte";
import ListMessage from "../../lib/ui/ListMessage.svelte";
import PaletteField from "../../lib/ui/PaletteField.svelte";
import PickerList, { optionId } from "./PickerList.svelte";

interface Props {
	openingName: string | undefined;
	hiddenFolders: LoadedPreference<boolean>;
	onpick: (choice?: RecentRepo) => void;
	onclose: () => void;
}

const { openingName, hiddenFolders, onpick, onclose }: Props = $props();

let field = $state<HTMLInputElement | null>(null);
let list = $state<PickerList>();
const listId = $props.id();

const showHidden = $derived(hiddenFolders.value);
const picker = new RecentPicker(getMinuteClock(), {
	get showHidden() {
		return showHidden;
	},
	focusField: () => field?.focus(),
	revealHighlighted: () => list?.revealHighlighted(),
	showFromTop: () => list?.showFromTop(),
	toggleHidden,
	pick: (repo) => onpick(repo),
	close: () => onclose(),
});
const shown = $derived(picker.shown);
const listed = $derived(
	!picker.loading && (picker.listing || picker.items.length > 0),
);
const nothingMatches = $derived(
	!picker.loading &&
		!picker.listing &&
		picker.items.length === 0 &&
		!picker.failure &&
		!(shown.kind === "all" && picker.noRecents),
);
const highlighted = $derived(picker.highlighted);
const backTo = $derived(
	shown.kind === "folder"
		? { name: shown.machine, tooltip: `Back to ${shown.machine}` }
		: { name: "every repository", tooltip: "Back" },
);

function toggleHidden() {
	hiddenFolders.choose(!showHidden);
}

function handleKeydown(event: KeyboardEvent) {
	const { action, preventDefault } = pickerKeyAction({
		key: event.key,
		queryEmpty: picker.search.text.length === 0,
		command: shortcutModifier(event),
		shift: event.shiftKey,
		completes: picker.completes,
	});
	if (preventDefault) event.preventDefault();

	picker.act(action);
}
</script>

<Dialog variant="palette" title="Open a Recent Repository" oncancel={onclose}>
	<PaletteField
		search={picker.search}
		list={{
			id: listId,
			open: listed,
			active:
				listed && highlighted
					? optionId(listId, picker.items.indexOf(highlighted))
					: undefined,
		}}
		bind:ref={field}
		onkeydown={handleKeydown}
		aria-label={picker.labels.search}
		placeholder={picker.labels.placeholder}
		leading={shown.kind === "all" ? undefined : back}
		trailing={shown.kind === "folder" ? hiddenToggle : undefined}
	/>
	<ListMessage
		children={openingName || picker.failure || nothingMatches
			? standing
			: undefined}
	/>

	{#if !picker.loading}
		{#if shown.kind === "all" && picker.noRecents}
			<div
				class={[
					"flex flex-col items-center gap-3 px-4 pt-6",
					listed ? "pb-2" : "pb-6",
				]}
			>
				<p class="text-body text-text-muted">No recent repositories</p>
				<Button variant="primary" size="lg" onclick={() => onpick()}>
					Open Repository
				</Button>
			</div>
		{/if}
		{#if listed}
			<PickerList bind:this={list} id={listId} {picker} />
		{/if}
		{#if shown.kind === "folder"}
			<footer
				class="shadow-hairline-top flex items-center min-h-bar px-3 py-1 shrink-0"
			>
				<KeyLegend shortcuts={picker.shortcuts} />
			</footer>
		{/if}
	{/if}
</Dialog>

{#snippet back()}
	<Button
		icon
		variant="ghost"
		aria-label="Back to {backTo.name}"
		tooltip={backTo.tooltip}
		onclick={() => picker.back()}
		><ArrowLeft /></Button
	>
{/snippet}

{#snippet hiddenToggle()}
	<Button
		icon
		variant="ghost"
		aria-label="Show hidden folders"
		aria-pressed={showHidden}
		aria-keyshortcuts={ariaShortcut("Shift+Period")}
		tooltip="Show hidden folders {shortcutLabel("⇧", ".")}"
		onclick={toggleHidden}
		>{#if showHidden}
			<Eye />
		{:else}
			<EyeOff />
		{/if}</Button
	>
{/snippet}

{#snippet standing()}
	{#if openingName}
		<p class="truncate">Opening {openingName}…</p>
	{/if}
	{#if picker.failure}
		<p>{picker.failure}</p>
	{:else if nothingMatches}
		<p>No matches</p>
	{/if}
{/snippet}
