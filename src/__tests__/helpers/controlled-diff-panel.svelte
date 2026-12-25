<script lang="ts">
import type { ComponentProps } from "svelte";
import DiffPanel from "../../components/diff/DiffPanel.svelte";
import type { Side, Thread } from "../../lib/command-replies.js";
import { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import type { ContentMode } from "../../lib/files/diff-modes.js";
import { displayPath } from "../../lib/files/file-status.js";
import { diffComposerTarget } from "../../lib/review/review-composer.svelte.js";
import { loadWith } from "./diff-load.js";
import { aThreadId } from "./review-ids.js";
import { aThread } from "./thread-fixture.js";

type DiffPanelProps = ComponentProps<typeof DiffPanel>;
type AppOwned =
	| "contentMode"
	| "oncontentmodechange"
	| "diffPreferences"
	| "load";
type Props = Omit<DiffPanelProps, AppOwned> &
	Partial<Pick<DiffPanelProps, AppOwned>>;

let {
	contentMode: suppliedContentMode = "hunk",
	oncontentmodechange,
	diffPreferences: suppliedPreferences,
	load = loadWith({}),
	composerTarget: suppliedTarget,
	...props
}: Props = $props();
const composerTarget = $derived(
	suppliedTarget ??
		diffComposerTarget({
			kind: props.diffKind,
			commitOid: props.commitDetail?.oid ?? null,
			filePath: props.selectedPath && displayPath(props.selectedPath),
		}),
);
// App mounts a diff only once the saved settings are read, so a panel given
// none waits for its own read the same way.
let diffPreferences = $state.raw<DiffPreferences | null>(null);
let contentMode = $state<ContentMode>("hunk");
let diffPanel = $state<{
	jumpToThread(thread: Thread, line: number, side: Side): void;
}>();

$effect(() => {
	contentMode = suppliedContentMode;
});

$effect(() => {
	if (suppliedPreferences) {
		diffPreferences = suppliedPreferences;
		return;
	}
	void DiffPreferences.load().then((preferences) => {
		diffPreferences = preferences;
	});
});

function handleContentModeChange(mode: ContentMode) {
	contentMode = mode;
	oncontentmodechange?.(mode);
}

/** Jumps to a line for a thread the diff draws no card for. */
export function scrollToLine(line: number, side: Side) {
	jumpToThread(aThread({ id: aThreadId("undrawn") }), line, side);
}

export function jumpToThread(thread: Thread, line: number, side: Side) {
	if (!diffPanel) throw new Error("the panel mounts once its settings load");
	diffPanel.jumpToThread(thread, line, side);
}
</script>

{#if diffPreferences}
	<DiffPanel
		bind:this={diffPanel}
		{...props}
		{contentMode}
		{diffPreferences}
		{load}
		{composerTarget}
		oncontentmodechange={handleContentModeChange}
	/>
{/if}
