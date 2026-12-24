<script lang="ts">
import ArrowLeft from "@lucide/svelte/icons/arrow-left";
import Eye from "@lucide/svelte/icons/eye";
import EyeOff from "@lucide/svelte/icons/eye-off";
import { getMinuteClock } from "../../lib/minute-clock.svelte.js";
import { RecentPicker } from "../../lib/picker/recent-picker.svelte.js";
import { pickerKeyAction } from "../../lib/picker/recent-picker-keys.js";
import type { RecentRepo } from "../../lib/picker/recent-repos.js";
import { hiddenFoldersPreference } from "../../lib/settings/shared-settings.js";
import { showToast } from "../../lib/toast.svelte.js";
import Button from "../../lib/ui/Button.svelte";
import Dialog from "../../lib/ui/Dialog.svelte";
import TextField from "../../lib/ui/TextField.svelte";
import PickerKeys from "./PickerKeys.svelte";
import PickerList from "./PickerList.svelte";

interface Props {
	openingName: string | undefined;
	onpick: (choice?: RecentRepo) => void;
	onclose: () => void;
}

let { openingName, onpick, onclose }: Props = $props();

let field = $state<HTMLInputElement | null>(null);
let list = $state<PickerList>();

const showHidden = $derived($hiddenFoldersPreference.value);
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
const backTo = $derived(
	shown.kind === "folder"
		? { name: shown.machine, tooltip: `Back to ${shown.machine}` }
		: { name: "every repository", tooltip: "Back" },
);

function toggleHidden() {
	const next = !showHidden;
	void hiddenFoldersPreference
		.update(() => next)
		.catch(() => {
			showToast("Could not save the hidden folders setting", "error");
		});
}

function handleKeydown(e: KeyboardEvent) {
	const { action, preventDefault } = pickerKeyAction({
		key: e.key,
		queryEmpty: picker.query.length === 0,
		// WebKit can end the composition before the Enter that confirms it
		// arrives, which still carries the input method's key code.
		composing: e.isComposing || e.keyCode === 229,
		command: e.metaKey,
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
			<TextField
				variant="palette"
				bind:ref={field}
				bind:value={picker.query}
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
					aria-keyshortcuts="Meta+Shift+Period"
					tooltip="Show hidden folders ⌘⇧."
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
		{#if picker.items.length > 0}
			<PickerList bind:this={list} {picker} />
		{/if}
		{#if shown.kind === "folder"}
			<PickerKeys keys={picker.keys} />
		{/if}
	{/if}
</Dialog>
