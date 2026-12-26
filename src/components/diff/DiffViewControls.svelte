<script lang="ts">
import Code2 from "@lucide/svelte/icons/code-2";
import Columns2 from "@lucide/svelte/icons/columns-2";
import Ellipsis from "@lucide/svelte/icons/ellipsis";
import Eye from "@lucide/svelte/icons/eye";
import FoldVertical from "@lucide/svelte/icons/fold-vertical";
import History from "@lucide/svelte/icons/history";
import Rows2 from "@lucide/svelte/icons/rows-2";
import UnfoldVertical from "@lucide/svelte/icons/unfold-vertical";
import type { BlameControls } from "../../lib/diff/diff-authors.svelte.js";
import type { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import {
	showDiffViewMenu,
	viewToggles,
} from "../../lib/diff/diff-view-menu.js";
import type { ShownDiff } from "../../lib/diff/shown-diff.svelte.js";
import type { DiffModes } from "../../lib/diff/view-modes.svelte.js";
import { reportErrorToast } from "../../lib/error-report.js";
import type { FileHistoryToggle } from "../../lib/history/file-history-toggle.js";
import { DIFF_ROW_FONT, measureRowMetrics } from "../../lib/row-metrics.js";
import Button from "../../lib/ui/Button.svelte";
import BlameToggle from "./BlameToggle.svelte";

interface Props {
	shown: Pick<ShownDiff, "kind" | "byteEscaped">;
	markdown: boolean;
	showsLines: boolean;
	preferences: DiffPreferences;
	modes: DiffModes;
	authors: BlameControls;
	fileHistory: FileHistoryToggle | null;
}

const {
	shown,
	markdown,
	showsLines,
	preferences,
	modes,
	authors,
	fileHistory,
}: Props = $props();

const renderModeLabel = $derived(
	modes.render === "source" ? "Show rendered markdown" : "Show source",
);
const contentModeLabel = $derived(
	modes.content === "hunk" ? "Show full file" : "Show hunks",
);
const layoutModeLabel = $derived(
	modes.layout === "inline" ? "Side-by-side view" : "Inline view",
);

let fontProbe = $state<HTMLSpanElement | null>(null);
let fixedPitch = $state(true);

$effect(() => {
	if (fontProbe) fixedPitch = measureRowMetrics(fontProbe).monospace;
});

function showMore(event: MouseEvent & { currentTarget: HTMLElement }) {
	const { blame, detection } = authors;

	showDiffViewMenu({
		anchor: event.currentTarget.getBoundingClientRect(),
		toggles: viewToggles(preferences, {
			wraps: fixedPitch,
			drawsInvisibles: !(markdown && modes.render === "rendered"),
		}),
		blame: blame && {
			detection,
			onchange: (chosen) => authors.changeDetection(chosen),
		},
	}).catch((error) =>
		reportErrorToast(error, "Could not show the view options"),
	);
}
</script>

<fieldset
	class="controls flex min-w-0 items-center gap-1"
	aria-label="Diff view controls"
>
	{#if markdown}
		<Button
			icon
			size="sm"
			variant="ghost"
			aria-label={renderModeLabel}
			tooltip={renderModeLabel}
			disabledReason={shown.byteEscaped
				? "Markdown previews require a UTF-8 file path"
				: undefined}
			onclick={() =>
				modes.chooseRender(modes.render === "source" ? "rendered" : "source")}
		>
			{#if modes.render === "source"}
				<Eye size={14} />
			{:else}
				<Code2 size={14} />
			{/if}
		</Button>
	{/if}

	{#if showsLines}
		{#if shown.kind !== "current_file"}
			<Button
				icon
				size="sm"
				variant="ghost"
				aria-label={contentModeLabel}
				tooltip={contentModeLabel}
				onclick={() =>
					modes.chooseContent(modes.content === "hunk" ? "full" : "hunk")}
			>
				{#if modes.content === "hunk"}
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
				modes.chooseLayout(modes.layout === "inline" ? "split" : "inline")}
		>
			{#if modes.layout === "inline"}
				<Columns2 size={14} />
			{:else}
				<Rows2 size={14} />
			{/if}
		</Button>

		{#if authors.blame}
			<BlameToggle
				column={authors.blame}
				onchange={(open) => preferences.changeBlameColumn(open)}
				onretry={() => authors.retryBlame()}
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
			class="absolute invisible pointer-events-none"
			bind:this={fontProbe}
			style:font-family={DIFF_ROW_FONT.fontFamily}
			style:font-size={DIFF_ROW_FONT.fontSize}
			style:line-height={DIFF_ROW_FONT.lineHeight}
		></span>
	{/if}
</fieldset>

<style>
@container diff-toolbar (min-width: 272px) and (max-width: 440px) {
	.controls {
		flex-wrap: wrap;
	}
}
</style>
