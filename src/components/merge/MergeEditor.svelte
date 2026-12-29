<script lang="ts">
import FoldVertical from "@lucide/svelte/icons/fold-vertical";
import UnfoldVertical from "@lucide/svelte/icons/unfold-vertical";
import type { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import { reportErrorToast } from "../../lib/error-report.js";
import { showFilePathMenu } from "../../lib/files/file-menu.js";
import { displayPath, type FileKey } from "../../lib/files/file-status.js";
import { type NamedShortcut, shortcutKeys } from "../../lib/keyboard.js";
import { MergeBase } from "../../lib/merge/merge-base.svelte.js";
import { MergeFile } from "../../lib/merge/merge-file.svelte.js";
import { onMergeKeys } from "../../lib/merge/merge-keys.js";
import { MergePanes } from "../../lib/merge/merge-panes.svelte.js";
import type { MergePicksStore } from "../../lib/merge/merge-picks.js";
import { MergeResolution } from "../../lib/merge/merge-resolution.svelte.js";
import { MergeRows } from "../../lib/merge/merge-rows.svelte.js";
import { getScheduler } from "../../lib/scheduler.js";
import Button from "../../lib/ui/Button.svelte";
import KeyLegend from "../../lib/ui/KeyLegend.svelte";
import LinkButton from "../../lib/ui/LinkButton.svelte";
import PaneBar from "../../lib/ui/PaneBar.svelte";
import PaneMessage from "../../lib/ui/PaneMessage.svelte";
import { registerUpdateBlocker } from "../../lib/updates/updates-context.js";
import DiffTextControls from "../diff/DiffTextControls.svelte";
import FilePathLabel from "../files/FilePathLabel.svelte";
import MergeBaseDialog from "./MergeBaseDialog.svelte";
import MergeKeptDraft from "./MergeKeptDraft.svelte";
import MergeOutputPanel from "./MergeOutputPanel.svelte";
import MergeSourceSide from "./MergeSourceSide.svelte";

interface Props {
	diffPreferences: DiffPreferences;
	keysActive: boolean;
	repoPath: string;
	filePath: FileKey;
	unlistedDraft: boolean;
	onclose: () => void;
	onresolved: () => void;
	picks: MergePicksStore;
}

const {
	diffPreferences,
	keysActive,
	repoPath,
	filePath,
	unlistedDraft,
	onclose,
	onresolved,
	picks,
}: Props = $props();

let editor = $state<HTMLElement>();

const resolution: MergeResolution = new MergeResolution({
	regions: () => file.regions,
	held: () => file.held,
});
const file: MergeFile = new MergeFile({
	resolution,
	picks: () => picks,
	repoPath: () => repoPath,
	filePath: () => filePath,
	unlistedDraft: () => unlistedDraft,
	position: () => panes.position(),
	onleave: () => base.drop(),
	onopen: (position) => panes.open(position),
	onclose: () => onclose(),
	onresolved: () => onresolved(),
});
const base: MergeBase = new MergeBase(file);
const rows = new MergeRows({
	sides: () => file.open?.sides,
	conflicts: () => resolution.conflicts,
	contextLines: () => diffPreferences.contextLines.value,
	wordWrap: () => diffPreferences.wordWrap.value,
	showInvisibles: () => diffPreferences.showInvisibles.value,
});
const panes: MergePanes = new MergePanes(getScheduler(), {
	rows,
	resolution,
	sides: () => file.open?.sides,
});

onMergeKeys({
	active: () => keysActive && file.open !== null && !file.held,
	editor: () => editor,
	save: () => file.save(),
	canStep: (direction) => (direction === 1 ? panes.hasNext : panes.hasPrevious),
	step: (direction) => panes.step(direction),
});
registerUpdateBlocker(
	() => "Finish or close the merge editor before restarting.",
);

const SAVE: NamedShortcut = {
	keys: shortcutKeys("↵"),
	action: "Save and Mark Resolved",
};
const STEP: NamedShortcut = {
	keys: ["[", "]"],
	action: "Previous / Next Conflict",
};
const shortcuts = $derived(
	resolution.conflicts.length > 0 ? [STEP, SAVE] : [SAVE],
);
const foldLabel = $derived(
	rows.wholeFile ? "Show conflicts with context" : "Show full file",
);

function openPathMenu(event: MouseEvent) {
	event.preventDefault();
	const open = file.open;
	if (!open || file.loading) return;

	const fromKeyboard = event.type === "click" && event.detail === 0;
	const opener =
		fromKeyboard && event.currentTarget instanceof HTMLElement
			? event.currentTarget.getBoundingClientRect()
			: event;
	void showFilePathMenu({
		repoPath: open.repo,
		path: open.path,
		oldPath: null,
		opener,
		onfilehistory: null,
	}).catch((error) => reportErrorToast(error, "Could not open path menu"));
}
</script>

{#snippet controls(path: string)}
	<section aria-label="Merge file controls" class="shrink-0">
		<PaneBar>
			<span class="flex-1 min-w-0">
				<LinkButton
					truncate
					aria-label={`Path actions for ${path}`}
					aria-haspopup="menu"
					onclick={openPathMenu}
					oncontextmenu={openPathMenu}
				>
					<FilePathLabel {path} />
				</LinkButton>
			</span>
			{#snippet actions()}
				<Button
					icon
					size="sm"
					variant="ghost"
					aria-label={foldLabel}
					tooltip={foldLabel}
					onclick={() => rows.toggleWholeFile()}
				>
					{#if rows.wholeFile}
						<FoldVertical />
					{:else}
						<UnfoldVertical />
					{/if}
				</Button>
				<DiffTextControls
					showInvisibles={diffPreferences.showInvisibles.value}
					wordWrap={diffPreferences.wordWrap.value}
					fixedPitch={rows.fixedPitch}
					onshowinvisibleschange={(show) =>
						diffPreferences.showInvisibles.choose(show)}
					onwordwrapchange={(wrap) => diffPreferences.wordWrap.choose(wrap)}
				/>
			{/snippet}
		</PaneBar>
	</section>
{/snippet}

{#snippet keys()}
	<footer
		class="min-h-bar bg-surface shadow-hairline-top flex items-center px-2 py-1 shrink-0"
	>
		<KeyLegend {shortcuts} />
	</footer>
{/snippet}

<section
	bind:this={editor}
	aria-label="Merge editor"
	class="h-full flex flex-col bg-bg"
	aria-busy={file.loading}
	inert={file.loading && file.shown !== null}
>
	{#if !file.shown}
		<PaneMessage tone="busy">Loading merge editor…</PaneMessage>
	{:else if file.shown.kind === "recover"}
		{@const draft = file.shown}
		<MergeKeptDraft
			{draft}
			reopens={!unlistedDraft}
			{onclose}
			onretry={() => file.retry()}
			ondiscard={() => file.discardDraft(draft)}
		/>
	{:else if file.shown.kind === "error"}
		{@const { failure, retryable } = file.shown}
		<PaneMessage tone="fault" cause={failure.cause}>
			{failure.sentence}
			{#snippet actions()}
				<Button aria-label="Close merge editor" onclick={onclose}>Close</Button>
				{#if retryable}
					<Button onclick={() => file.retry()}>Retry</Button>
				{/if}
			{/snippet}
		</PaneMessage>
	{:else}
		{@const { path, sides } = file.shown}
		{@const showInvisibles = diffPreferences.showInvisibles.value}
		{@render controls(displayPath(path))}
		<div class="merge-sources flex flex-1 min-h-0">
			<MergeSourceSide
				side="ours"
				{file}
				{resolution}
				{rows}
				{panes}
				{showInvisibles}
				onshowbase={sides.base_oid
					? (row, opener) => base.show(row, opener)
					: undefined}
			/>
			<MergeSourceSide
				side="theirs"
				{file}
				{resolution}
				{rows}
				{panes}
				{showInvisibles}
			/>
		</div>
		<MergeOutputPanel
			{path}
			{file}
			{resolution}
			{rows}
			{panes}
			{showInvisibles}
			{onclose}
		/>
		{@render keys()}
	{/if}
</section>

{#if base.shown}
	<MergeBaseDialog
		base={base.shown}
		{filePath}
		wordWrap={diffPreferences.wordWrap.value}
		onclose={() => base.close()}
	/>
{/if}

<style>
.merge-sources {
	container: merge-sources / inline-size;
}
</style>
