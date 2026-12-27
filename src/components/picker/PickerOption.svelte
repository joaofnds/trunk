<script lang="ts">
import ArrowUp from "@lucide/svelte/icons/arrow-up";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import FolderIcon from "@lucide/svelte/icons/folder";
import FolderGit from "@lucide/svelte/icons/folder-git-2";
import type { MacStanding } from "../../lib/machines/mac-standing.js";
import type { MachineAnswers } from "../../lib/machines/machine-answers.svelte.js";
import { getMinuteClock } from "../../lib/minute-clock.svelte.js";
import { folderName, repositoryName } from "../../lib/path.js";
import type { PickerChoice } from "../../lib/picker/recent-picker-items.js";
import { relativeLabel } from "../../lib/relative-time.js";
import ListOption from "../../lib/ui/ListOption.svelte";
import StatusDot from "../../lib/ui/StatusDot.svelte";
import PathMatchText from "../files/PathMatchText.svelte";

interface Props {
	id: string;
	choice: PickerChoice;
	machines: MachineAnswers;
	selected: boolean;
	onhighlight: () => void;
	onchoose: () => void;
}

const { id, choice, machines, selected, onhighlight, onchoose }: Props =
	$props();

const clock = getMinuteClock();

function nameStart({
	name,
	path,
}: {
	readonly name: string;
	readonly path: string;
}): number {
	return path.endsWith(name) ? path.length - name.length : path.length;
}
</script>

{#snippet repository({
	name,
	path,
	marks,
}: Extract<PickerChoice, { kind: "repository" }>)}
	<span class="text-body font-semibold truncate text-text"
		><PathMatchText
			text={name}
			positions={marks}
			offset={nameStart({ name, path })}
		/></span
	>
	<span class="text-callout truncate text-text-muted"
		><PathMatchText text={path} positions={marks} /></span
	>
{/snippet}

{#snippet machine(name: string, standing: MacStanding)}
	<span class="flex min-w-0 flex-1 flex-col">
		<span class="flex items-center gap-2">
			<StatusDot tone={standing.tone} />
			<span class="truncate text-body font-semibold text-text">{name}</span>
			<span class="truncate text-callout text-text-muted"
				>{standing.label}</span
			>
		</span>
		{#if standing.advice}
			<span class="truncate pl-5 text-callout text-text-subtle"
				>{standing.advice}</span
			>
		{/if}
	</span>
	{#if standing.sharing}
		<span class="shrink-0 text-text-subtle"><ChevronRight size={14} /></span>
	{/if}
{/snippet}

{#snippet entry({ entry, marks }: Extract<PickerChoice, { kind: "entry" }>)}
	<span class="shrink-0 text-text-subtle">
		{#if entry.repository}
			<FolderGit size={14} />
		{:else}
			<FolderIcon size={14} />
		{/if}
	</span>
	<span
		class={[
			"truncate text-body",
			entry.hidden ? "text-text-muted" : "text-text",
		]}
		><PathMatchText text={folderName(entry.path)} positions={marks} /></span
	>
	{#if entry.repository}
		<span class="sr-only">Repository</span>
	{/if}
	<span class="ml-auto shrink-0 text-callout text-text-subtle"
		>{relativeLabel(entry.modified, { nowMinute: clock.minute })}</span
	>
	{#if !entry.repository}
		<span class="shrink-0 text-text-subtle"><ChevronRight size={14} /></span>
	{/if}
{/snippet}

<ListOption
	{id}
	layout={choice.kind === "repository" ? "stack" : "row"}
	{selected}
	onmousemove={onhighlight}
	onclick={onchoose}
>
	{#if choice.kind === "repository"}
		{@render repository(choice)}
	{:else if choice.kind === "mac"}
		{@render machine(choice.mac.name, machines.standingOf(choice.mac))}
	{:else if choice.kind === "browse"}
		<span class="shrink-0 text-text-subtle"><FolderIcon size={14} /></span>
		<span class="truncate text-body text-text"
			>Browse folders on {choice.machine}…</span
		>
	{:else if choice.kind === "here"}
		<span class="shrink-0 text-text-subtle"><FolderGit size={14} /></span>
		<span class="truncate text-body font-semibold text-text"
			>Open {repositoryName(choice.name)}</span
		>
	{:else if choice.kind === "up"}
		<span class="shrink-0 text-text-subtle"><ArrowUp size={14} /></span>
		<span class="truncate text-body text-text-muted"
			><span aria-hidden="true">..</span
			><span class="sr-only">Up to the enclosing folder</span></span
		>
	{:else}
		{@render entry(choice)}
	{/if}
</ListOption>
