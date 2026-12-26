<script lang="ts">
import Code2 from "@lucide/svelte/icons/code-2";
import Columns2 from "@lucide/svelte/icons/columns-2";
import Ellipsis from "@lucide/svelte/icons/ellipsis";
import Eye from "@lucide/svelte/icons/eye";
import FoldVertical from "@lucide/svelte/icons/fold-vertical";
import History from "@lucide/svelte/icons/history";
import Rows2 from "@lucide/svelte/icons/rows-2";
import UnfoldVertical from "@lucide/svelte/icons/unfold-vertical";
import type { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import { type ViewToggle, viewToggles } from "../../lib/diff/diff-view-menu.js";
import type { ShownDiff } from "../../lib/diff/shown-diff.svelte.js";
import type { PanelDiffKind } from "../../lib/files/diff-kind.js";
import type {
	ContentMode,
	LayoutMode,
	RenderMode,
} from "../../lib/files/diff-modes.js";
import type { BlameColumn } from "../../lib/history/blame-column.svelte.js";
import type { FileHistoryToggle } from "../../lib/history/file-history-toggle.js";
import { DIFF_ROW_FONT, measureRowMetrics } from "../../lib/row-metrics.js";
import Button from "../../lib/ui/Button.svelte";
import BlameToggle from "./BlameToggle.svelte";

interface Props {
	shown: Pick<ShownDiff, "byteEscaped">;
	diffKind: PanelDiffKind;
	markdown: boolean;
	showsLines: boolean;
	contentMode: ContentMode;
	renderMode: RenderMode;
	preferences: DiffPreferences;
	oncontentmodechange: (mode: ContentMode) => void;
	onlayoutmodechange: (mode: LayoutMode) => void;
	onrendermodechange: (mode: RenderMode) => void;
	blame: Pick<BlameColumn, "file" | "status"> | null;
	onblameretry: () => void;
	fileHistory: FileHistoryToggle | null;
	onmore: (anchor: DOMRect, toggles: readonly ViewToggle[]) => void;
}

let {
	shown,
	diffKind,
	markdown,
	showsLines,
	contentMode,
	renderMode,
	preferences,
	oncontentmodechange,
	onlayoutmodechange,
	onrendermodechange,
	blame,
	onblameretry,
	fileHistory,
	onmore,
}: Props = $props();

const renderModeLabel = $derived(
	renderMode === "source" ? "Show rendered markdown" : "Show source",
);
const contentModeLabel = $derived(
	contentMode === "hunk" ? "Show full file" : "Show hunks",
);
const layoutModeLabel = $derived(
	preferences.layoutMode.value === "inline"
		? "Side-by-side view"
		: "Inline view",
);

let fontProbe = $state<HTMLSpanElement | null>(null);
let fixedPitch = $state(true);

$effect(() => {
	if (fontProbe) fixedPitch = measureRowMetrics(fontProbe).monospace;
});

function showMore(event: MouseEvent & { currentTarget: HTMLElement }) {
	onmore(
		event.currentTarget.getBoundingClientRect(),
		viewToggles(preferences, {
			wraps: fixedPitch,
			drawsInvisibles: !(markdown && renderMode === "rendered"),
		}),
	);
}
</script>

<fieldset class="controls" aria-label="Diff view controls">
	{#if markdown}
		<Button
			icon
			size="sm"
			variant="ghost"
			disabled={shown.byteEscaped}
			aria-label={renderModeLabel}
			tooltip={shown.byteEscaped
				? "Markdown previews require a UTF-8 file path"
				: renderModeLabel}
			onclick={() =>
				onrendermodechange(renderMode === "source" ? "rendered" : "source")}
		>
			{#if renderMode === "source"}
				<Eye size={14} />
			{:else}
				<Code2 size={14} />
			{/if}
		</Button>
	{/if}

	{#if showsLines}
		{#if diffKind !== "current_file"}
			<Button
				icon
				size="sm"
				variant="ghost"
				aria-label={contentModeLabel}
				tooltip={contentModeLabel}
				onclick={() =>
					oncontentmodechange(contentMode === "hunk" ? "full" : "hunk")}
			>
				{#if contentMode === "hunk"}
					<UnfoldVertical size={14} />
				{:else}
					<FoldVertical size={14} />
				{/if}
			</Button>
		{/if}

		<Button
			icon
			size="sm"
			variant="ghost"
			aria-label={layoutModeLabel}
			tooltip={layoutModeLabel}
			onclick={() =>
				onlayoutmodechange(
					preferences.layoutMode.value === "inline" ? "split" : "inline",
				)}
		>
			{#if preferences.layoutMode.value === "inline"}
				<Columns2 size={14} />
			{:else}
				<Rows2 size={14} />
			{/if}
		</Button>

		{#if blame}
			<BlameToggle
				column={blame}
				onchange={(open) => preferences.changeBlameColumn(open)}
				onretry={onblameretry}
			/>
		{/if}
	{/if}
	{#if fileHistory}
		<Button
			icon
			size="sm"
			variant="ghost"
			aria-label="File history"
			aria-pressed={fileHistory.open}
			tooltip="File history"
			disabled={fileHistory.pending}
			onclick={() => fileHistory.press()}
		>
			<History size={14} aria-hidden="true" />
		</Button>
	{/if}
	{#if showsLines}
		<Button
			icon
			size="sm"
			variant="ghost"
			aria-label="More view options"
			aria-haspopup="menu"
			tooltip="More view options"
			onclick={showMore}
		>
			<Ellipsis size={14} aria-hidden="true" />
		</Button>
		<span
			class="font-probe"
			bind:this={fontProbe}
			style:font-family={DIFF_ROW_FONT.fontFamily}
			style:font-size={DIFF_ROW_FONT.fontSize}
			style:line-height={DIFF_ROW_FONT.lineHeight}
		></span>
	{/if}
</fieldset>

<style>
.controls {
	display: flex;
	align-items: center;
	gap: var(--space-1);
	min-inline-size: 0;
}

.font-probe {
	position: absolute;
	visibility: hidden;
	pointer-events: none;
}

@container diff-toolbar (min-width: 272px) and (max-width: 440px) {
	.controls {
		flex-wrap: wrap;
	}
}
</style>
