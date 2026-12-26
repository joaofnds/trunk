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
import TextField from "../../lib/ui/TextField.svelte";
import PickerKeys from "./PickerKeys.svelte";
import PickerList, { optionId } from "./PickerList.svelte";

interface Props {
	openingName: string | undefined;
	hiddenFolders: LoadedPreference<boolean>;
	onpick: (choice?: RecentRepo) => void;
	onclose: () => void;
}

let { openingName, hiddenFolders, onpick, onclose }: Props = $props();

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
	toggleHidden,
	pick: (repo) => onpick(repo),
	close: () => onclose(),
});
const shown = $derived(picker.shown);
const listed = $derived(!picker.loading && picker.items.length > 0);
const highlighted = $derived(picker.choices.at(picker.highlighted));
const backTo = $derived(
	shown.kind === "folder"
		? { name: shown.machine, tooltip: `Back to ${shown.machine}` }
		: { name: "every repository", tooltip: "Back" },
);

function toggleHidden() {
	hiddenFolders.choose(!showHidden);
}

function handleKeydown(e: KeyboardEvent) {
	const { action, preventDefault } = pickerKeyAction({
		key: e.key,
		queryEmpty: picker.query.length === 0,
		command: shortcutModifier(e),
		shift: e.shiftKey,
		completes: picker.completes,
	});
	if (preventDefault) e.preventDefault();

	picker.act(action);
}
</script>

<Dialog variant="palette" title="Open a recent repository" oncancel={onclose}>
	<div class="flex items-center gap-1 pl-2">
		{#if shown.kind !== "all"}
			<Button
				icon
				variant="ghost"
				aria-label="Back to {backTo.name}"
				tooltip={backTo.tooltip}
				onclick={() => picker.back()}
				><ArrowLeft size={14} /></Button
			>
		{/if}
		<div class="min-w-0 flex-1">
			<!-- biome-ignore lint/a11y/useAriaActivedescendantWithTabindex: TextField renders a native input, which is tabbable already. -->
			<TextField
				variant="palette"
				bind:ref={field}
				bind:value={picker.query}
				role="combobox"
				aria-expanded={listed}
				aria-controls={listed ? listId : undefined}
				aria-autocomplete="list"
				aria-activedescendant={listed && highlighted
					? optionId(listId, picker.items.indexOf(highlighted))
					: undefined}
				onkeydown={handleKeydown}
				aria-label={picker.labels.search}
				placeholder={picker.labels.placeholder}
			/>
		</div>
		{#if shown.kind === "folder"}
			<div class="pr-2">
				<Button
					icon
					variant="ghost"
					aria-label="Show hidden folders"
					aria-pressed={showHidden}
					aria-keyshortcuts={ariaShortcut("Shift+Period")}
					tooltip="Show hidden folders {shortcutLabel("⇧", ".")}"
					onclick={toggleHidden}
					>{#if showHidden}
						<Eye size={14} />
					{:else}
						<EyeOff size={14} />
					{/if}</Button
				>
			</div>
		{/if}
	</div>
	<div role="status" class="text-callout text-text-subtle">
		{#if openingName}
			<p class="truncate px-3 py-2">Opening {openingName}…</p>
		{/if}
		{#if picker.failure}
			<p class="px-3 py-2">{picker.failure}</p>
		{/if}
	</div>

	{#if !picker.loading}
		{#if shown.kind === "all" && picker.noRecents}
			<div class="flex flex-col items-center gap-3 px-4 py-6">
				<p class="text-body text-text-muted">No recent repositories</p>
				<Button variant="primary" size="lg" onclick={() => onpick()}>
					Open Repository
				</Button>
			</div>
		{:else if picker.items.length === 0 && !picker.failure}
			<div class="px-4 py-6 text-body text-center text-text-muted">
				No matches
			</div>
		{/if}
		{#if listed}
			<PickerList bind:this={list} id={listId} {picker} />
		{/if}
		{#if shown.kind === "folder"}
			<PickerKeys keys={picker.keys} />
		{/if}
	{/if}
</Dialog>
