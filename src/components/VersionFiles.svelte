<script lang="ts">
import ChevronLeft from "@lucide/svelte/icons/chevron-left";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import { tick } from "svelte";
import type { FileHistoryVisit } from "../lib/file-history-visit.svelte.js";
import { distinctFileNames } from "../lib/file-names.js";
import {
	displayPath,
	fileKey,
	fileStatusOf,
	toFileStatusList,
} from "../lib/file-status.js";
import { pageFonts } from "../lib/page-fonts.svelte.js";
import { createPathFilter } from "../lib/path-filter.js";
import { STATUS_BADGES } from "../lib/status-badges.js";
import type { FileStatus } from "../lib/types.js";
import Button from "../lib/ui/Button.svelte";
import FilePathLabel from "./FilePathLabel.svelte";
import FindPalette from "./FindPalette.svelte";

interface Props {
	visit: FileHistoryVisit;
}

let { visit }: Props = $props();

let strip = $state<HTMLElement | null>(null);
const listed = $derived(visit.changedFiles);
const files = $derived(listed?.status === "ready" ? listed.files : []);
const names = $derived(distinctFileNames(files.map(fileKey)));
const shown = $derived(visit.version?.path ?? null);
const counted = $derived(
	`${files.length} ${files.length === 1 ? "file" : "files"}`,
);
const findFile = $derived(createPathFilter(toFileStatusList(files)));
let finding = $state(false);
// The strip takes one Tab stop, on the file shown, or on the first file where
// the file shown is not one the commit changed.
const tabStop = $derived(
	Math.max(
		0,
		files.findIndex((file) => fileKey(file) === shown),
	),
);

const ROW =
	"shrink-0 flex min-w-0 items-center gap-1 px-3 py-1 shadow-hairline";
const COUNT = "tabular-nums text-text-muted";
const RULE = "w-px self-stretch bg-border";
const STRIP = "files flex min-w-0 flex-1 items-center gap-1 overflow-x-auto";
const LETTER = "shrink-0 font-mono text-caption";
const DIRECTORY = "text-caption text-text-muted";
const FAILED = "min-w-0 flex-1 truncate text-small text-text-muted";

// The edges the files run past, faded as the tab strip's are.
let fades = $state.raw({ start: false, end: false });

$effect(() => {
	if (shown === null || files.length === 0) return;
	pressed()?.scrollIntoView({ block: "nearest", inline: "nearest" });
	measure();
});

$effect(() => {
	if (strip === null) return;
	pageFonts();
	measure();
	const observer = new ResizeObserver(measure);
	observer.observe(strip);
	return () => observer.disconnect();
});

function measure() {
	if (strip === null) return;
	const { scrollLeft, scrollWidth, clientWidth } = strip;
	fades = {
		start: scrollLeft > 0,
		end: Math.ceil(scrollLeft + clientWidth) < scrollWidth,
	};
}

function pressed(): HTMLElement | null {
	return strip?.querySelector<HTMLElement>('[aria-pressed="true"]') ?? null;
}

function described(file: FileStatus): string {
	return `${displayPath(fileKey(file))}, ${STATUS_BADGES[file.status].title}`;
}

function chose(file: FileStatus) {
	finding = false;
	void visit.showFile(fileKey(file));
}

/** Steps through the files with the arrows, as a tab list does, keeping the
 *  focus on the file shown. */
async function keyed(event: KeyboardEvent) {
	const step =
		event.key === "ArrowRight"
			? visit.nextFile()
			: event.key === "ArrowLeft"
				? visit.previousFile()
				: null;
	if (step === null) return;

	event.preventDefault();
	event.stopPropagation();
	await step;
	await tick();
	pressed()?.focus();
}
</script>

<!--
	The files the commit of the version changed, the one shown pressed. A press
	shows another of them in place of the file the history lists, and the
	chevrons and the arrows step through them in order.
-->
{#if listed !== null}
	<div class={ROW}>
		{#if listed.status === "failed"}
			<span class={FAILED}
				>Could not list the commit's files: {listed.message}</span
			>
			<Button size="sm" onclick={() => void visit.retryChangedFiles()}
				>Retry</Button
			>
		{:else}
			{#if listed.status === "ready"}
				<Button
					variant="ghost"
					size="sm"
					aria-haspopup="dialog"
					tooltip="Find a file this commit changed"
					onclick={() => (finding = true)}
					><span class={COUNT}>{counted}</span></Button
				>
				<span class={RULE} aria-hidden="true"></span>
			{/if}
			<fieldset
				bind:this={strip}
				class={STRIP}
				class:fades-start={fades.start}
				class:fades-end={fades.end}
				aria-label="Changed files"
				data-scroll-thumb="none"
				onscroll={measure}
			>
				{#each files as file, i (fileKey(file))}
					{@const key = fileKey(file)}
					{@const badge = STATUS_BADGES[fileStatusOf(file.status)]}
					{@const name = names[i]}
					<Button
						variant="ghost"
						size="sm"
						aria-pressed={key === shown}
						aria-label="{displayPath(key)}, {badge.title}"
						tooltip={displayPath(key)}
						tabindex={i === tabStop ? 0 : -1}
						onclick={() => void visit.showFile(key)}
						onkeydown={keyed}
					>
						<span class={LETTER} style:color={badge.color} aria-hidden="true"
							>{badge.letter}</span
						>
						{name?.name}
						{#if name?.directory}
							<span class={DIRECTORY}>{name.directory}</span>
						{/if}
					</Button>
				{/each}
			</fieldset>
			<Button
				icon
				size="sm"
				variant="ghost"
				aria-label="Previous changed file"
				tooltip="Previous changed file"
				disabled={!visit.canStepPreviousFile}
				onclick={() => void visit.previousFile()}
				><ChevronLeft size={14} aria-hidden="true" /></Button
			>
			<Button
				icon
				size="sm"
				variant="ghost"
				aria-label="Next changed file"
				tooltip="Next changed file"
				disabled={!visit.canStepNextFile}
				onclick={() => void visit.nextFile()}
				><ChevronRight size={14} aria-hidden="true" /></Button
			>
		{/if}
	</div>
{/if}

{#if finding && visit.version}
	<FindPalette
		title="{counted} in {visit.version.commit.slice(0, 7)}"
		label="Find a file this commit changed"
		placeholder="Filter files by name or path…"
		listLabel="Matching files"
		find={findFile}
		keyOf={(file) => file.path}
		empty="No file this commit changed matches"
		rowLabel={described}
		onchoose={chose}
		oncancel={() => (finding = false)}
	>
		{#snippet row(file)}
			{@const badge = STATUS_BADGES[file.status]}
			<span class={LETTER} style:color={badge.color} aria-hidden="true"
				>{badge.letter}</span
			>
			<FilePathLabel
				path={file.path}
				oldPath={file.old_path}
				match={file.match}
			/>
		{/snippet}
	</FindPalette>
{/if}

<style>
/* The strip scrolls sideways under the pointer and keeps the file shown in
   view. It fades the edges the files run past, as the tab strip does, in place
   of a scroll thumb that would cover the file names, and keeps the file it
   brings into view clear of a fade. */
.files {
	scrollbar-width: none;
	scroll-padding-inline: var(--space-6);
}

.files.fades-start {
	mask-image: linear-gradient(to right, transparent, black var(--space-6));
}

.files.fades-end {
	mask-image: linear-gradient(to left, transparent, black var(--space-6));
}

.files.fades-start.fades-end {
	mask-image: linear-gradient(
		to right,
		transparent,
		black var(--space-6),
		black calc(100% - var(--space-6)),
		transparent
	);
}
</style>
