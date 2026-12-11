<script lang="ts">
import ArrowLeft from "@lucide/svelte/icons/arrow-left";
import ArrowUp from "@lucide/svelte/icons/arrow-up";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import Eye from "@lucide/svelte/icons/eye";
import EyeOff from "@lucide/svelte/icons/eye-off";
import FolderIcon from "@lucide/svelte/icons/folder";
import FolderGit from "@lucide/svelte/icons/folder-git-2";
import FolderInput from "@lucide/svelte/icons/folder-input";
import { tick } from "svelte";
import { isTrunkError, safeInvoke } from "../lib/invoke.js";
import {
	type FolderThere,
	folderFailure,
	folderItems,
	type Item,
	type Macs,
	pickerItems,
	type Recent,
	type RepositoryThere,
	shownPath,
	standingOf,
	type View,
	wayBack,
} from "../lib/machines-picker.js";
import { currentMinute } from "../lib/now.svelte.js";
import { displayPath, folderName, repositoryName } from "../lib/path.js";
import {
	clampHighlightedIdx,
	nextHighlightedIdx,
	pickerKeyAction,
} from "../lib/recent-picker-keys.js";
import { relativeLabel } from "../lib/relative-time.js";
import { getRecentRepos, type RecentRepo } from "../lib/store.js";
import Button from "../lib/ui/Button.svelte";
import Dialog from "../lib/ui/Dialog.svelte";
import ListOption from "../lib/ui/ListOption.svelte";
import StatusDot from "../lib/ui/StatusDot.svelte";
import TextField from "../lib/ui/TextField.svelte";

interface Props {
	open: boolean;
	openingName?: string;
	onpick: (choice?: RecentRepo) => void;
	onclose: () => void;
}

let { open: visible, openingName, onpick, onclose }: Props = $props();

let query = $state("");
let recents = $state<RecentRepo[]>([]);
let resolvedPaths = $state<Record<string, string>>({});
let highlightedIdx = $state(0);
let loading = $state(false);
let inputEl = $state<HTMLInputElement | null>(null);
let listEl: HTMLDivElement | undefined = $state();

let view = $state<View>({ kind: "all" });
let macs = $state<Macs | null>(null);
let asked = $state<Record<string, Recent>>({});
/** The folder on show while browsing a Mac, `undefined` until it answers. */
let folder = $state<FolderThere | undefined>();
/** Each Mac's home, the folder browsing it starts in. */
let homes = $state<Record<string, string>>({});
let showHidden = $state(false);
/** Which opening of the picker the answers now arriving belong to. */
let opening = 0;
/** Which view the folder now arriving was asked for. */
let viewing = 0;

const items = $derived(
	view.kind === "folder"
		? folderItems(query, folder, showHidden)
		: pickerItems(view, query, recents, macs, asked),
);
const choices = $derived(items.filter(isChoice));
const nowMinute = $derived(currentMinute());
const failure = $derived(view.kind === "folder" ? folderFailure(folder) : null);
const shownFolder = $derived(
	view.kind === "folder"
		? shownPath(
				folder?.kind === "listed" ? folder.path : (view.asked ?? "~"),
				homes[view.machine],
			)
		: "",
);

function isChoice(item: Item): boolean {
	return item.kind !== "section" && item.kind !== "notice";
}

$effect(() => {
	if (!visible) return;
	opening += 1;
	const thisOpening = opening;
	view = { kind: "all" };
	macs = null;
	asked = {};
	folder = undefined;
	homes = {};
	showHidden = false;
	listMacs(thisOpening);
	(async () => {
		loading = true;
		query = "";
		highlightedIdx = 0;

		recents = await getRecentRepos();
		loading = false;
		await tick();
		inputEl?.focus();
	})();
});

async function listMacs(thisOpening: number) {
	const listed = await safeInvoke<Macs>("list_macs").catch(() => null);
	if (thisOpening !== opening) return;

	macs = listed;
	if (listed?.kind !== "listed") return;
	for (const mac of listed.macs) {
		if (mac.online) ask(mac.name, thisOpening);
	}
}

async function ask(machine: string, thisOpening: number) {
	const answer = await safeInvoke<Recent>("machine_recent_repositories", {
		machine,
	}).catch(
		(error: unknown): Recent => ({
			kind: "failed",
			why: isTrunkError(error) ? error.message : String(error),
		}),
	);
	if (thisOpening !== opening) return;

	asked[machine] = answer;
}

async function reconnect(machine: string) {
	const thisOpening = opening;
	delete asked[machine];

	await safeInvoke<void>("reconnect_machine", { machine }).catch(() => {});
	if (thisOpening !== opening) return;

	ask(machine, thisOpening);
}

async function go(to: View) {
	viewing += 1;
	view = to;
	query = "";
	highlightedIdx = 0;
	await tick();
	inputEl?.focus();
}

/** Show `named` on `machine`, its home where `null`, once the Mac lists it. */
async function browse(machine: string, named: string | null) {
	folder = undefined;
	go({ kind: "folder", machine, asked: named });
	const thisView = viewing;

	const answer = await safeInvoke<FolderThere>("machine_folder", {
		machine,
		folder: named,
	}).catch(
		(error: unknown): FolderThere => ({
			kind: "failed",
			why: isTrunkError(error) ? error.message : String(error),
		}),
	);
	if (thisView !== viewing) return;

	folder = answer;
	if (named === null && answer.kind === "listed") homes[machine] = answer.path;
}

/** Back from the folder on show: up to the folder that holds it, or back to
 *  the Mac from its home. */
function back(machine: string) {
	const way = wayBack(folder, homes[machine]);
	if (way.kind === "up") browse(machine, way.path);
	else go({ kind: "machine", machine });
}

function choose(item: Item) {
	const machine = view.kind === "folder" ? view.machine : "";
	switch (item.kind) {
		case "local":
			onpick(item.repo);
			return;
		case "mac": {
			const standing = standingOf(item.mac, asked[item.mac.name], nowMinute);
			if (standing.sharing) go({ kind: "machine", machine: item.mac.name });
			else if (standing.reconnects) reconnect(item.mac.name);
			return;
		}
		case "there":
			onpick({ name: repositoryName(item.repo.name), path: item.repo.name });
			return;
		case "browse":
			browse(item.machine, null);
			return;
		case "here":
			onpick({ name: repositoryName(item.name), path: item.name });
			return;
		case "up":
		case "go":
			browse(machine, item.path);
			return;
		case "entry":
			if (item.entry.repository)
				onpick({
					name: repositoryName(item.entry.name),
					path: item.entry.name,
				});
			else browse(machine, item.entry.path);
			return;
	}
}

function nameThere(repo: RepositoryThere): string {
	return folderName(repo.path);
}

// Lazily tildify paths for display.
$effect(() => {
	for (const repo of recents) {
		if (!(repo.path in resolvedPaths)) {
			displayPath(repo.path).then((p) => {
				resolvedPaths[repo.path] = p;
			});
		}
	}
});

// Keep highlight in bounds as the filter shrinks.
$effect(() => {
	highlightedIdx = clampHighlightedIdx(highlightedIdx, choices.length);
});

function scrollHighlightedIntoView() {
	const row = listEl?.querySelectorAll('[role="option"]')[highlightedIdx];
	if (row instanceof HTMLElement) {
		row.scrollIntoView({ block: "nearest" });
	}
}

function handleKeydown(e: KeyboardEvent) {
	const { action, preventDefault } = pickerKeyAction({
		key: e.key,
		queryEmpty: query.length === 0,
		// WebKit can end the composition before the Enter that confirms it
		// arrives, which still carries the input method's key code.
		composing: e.isComposing || e.keyCode === 229,
		command: e.metaKey,
		shift: e.shiftKey,
	});
	if (preventDefault) e.preventDefault();

	switch (action.kind) {
		case "highlight-down":
			highlightedIdx = nextHighlightedIdx(
				"down",
				highlightedIdx,
				choices.length,
			);
			scrollHighlightedIntoView();
			return;
		case "highlight-up":
			highlightedIdx = nextHighlightedIdx("up", highlightedIdx, choices.length);
			scrollHighlightedIntoView();
			return;
		case "pick": {
			const target = choices[highlightedIdx];
			if (target) choose(target);
			return;
		}
		case "close":
			if (e.key !== "Backspace") onclose();
			else if (view.kind === "folder") back(view.machine);
			else if (view.kind === "machine") go({ kind: "all" });
			else onclose();
			return;
		case "into": {
			const target = choices[highlightedIdx];
			if (
				view.kind === "folder" &&
				target?.kind === "entry" &&
				!target.entry.repository
			)
				browse(view.machine, target.entry.path);
			return;
		}
		case "toggle-hidden":
			if (view.kind === "folder") showHidden = !showHidden;
			return;
		case "ignore":
			return;
	}
}
</script>

{#if visible}
	<Dialog variant="palette" title="Open a recent repository" oncancel={onclose}>
		<div class="flex items-center gap-1 pl-2">
			{#if view.kind === "machine"}
				<Button
					icon
					variant="ghost"
					aria-label="Back to every repository"
					tooltip="Back"
					onclick={() => go({ kind: "all" })}
					><ArrowLeft size={14} /></Button
				>
			{:else if view.kind === "folder"}
				{@const machine = view.machine}
				<Button
					icon
					variant="ghost"
					aria-label="Back to {machine}"
					tooltip="Back to {machine}"
					onclick={() => go({ kind: "machine", machine })}
					><ArrowLeft size={14} /></Button
				>
				<span class="max-w-1/2 shrink-0 truncate text-callout text-text-muted"
					>{shownFolder}</span
				>
			{/if}
			<div class="min-w-0 flex-1">
				<TextField
					variant="palette"
					bind:ref={inputEl}
					bind:value={query}
					onkeydown={handleKeydown}
					aria-label={view.kind === "folder"
						? `Search folders on ${view.machine}`
						: view.kind === "machine"
							? `Search ${view.machine}`
							: "Search recent repositories"}
					placeholder={view.kind === "folder"
						? "Filter, or type a path"
						: view.kind === "machine"
							? `Search ${view.machine}`
							: "Search recent repositories"}
				/>
			</div>
			{#if view.kind === "folder"}
				<div class="pr-2">
					<Button
						icon
						variant="ghost"
						aria-label="Show hidden folders"
						aria-pressed={showHidden}
						aria-keyshortcuts="Meta+Shift+Period"
						tooltip="Show hidden folders ⌘⇧."
						onclick={() => (showHidden = !showHidden)}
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
			{#if failure}
				<p class="px-3 py-2">{failure}</p>
			{/if}
		</div>

		{#if loading}
			<!-- intentionally empty body while pruning -->
		{:else}
			{#if view.kind === "all" && recents.length === 0}
				<div class="flex flex-col items-center gap-3 px-4 py-6">
					<p class="text-body text-text-muted">No recent repositories</p>
					<Button variant="primary" size="lg" onclick={() => onpick()}>
						Open Repository
					</Button>
				</div>
			{:else if items.length === 0 && !failure}
				<div class="px-4 py-6 text-body text-center text-text-muted">
					No matches
				</div>
			{/if}
			{#if items.length > 0}
				<div
					bind:this={listEl}
					role="listbox"
					aria-label={view.kind === "folder"
						? `Folders in ${shownFolder} on ${view.machine}`
						: view.kind === "machine"
							? `Recent repositories on ${view.machine}`
							: "Recent repositories"}
					class="flex flex-col py-1 max-h-dropdown-max overflow-y-auto"
				>
					{#each items as item, idx (idx)}
						{@const choice = choices.indexOf(item)}
						{#if item.kind === "section"}
							<div class="px-3 pt-3 pb-1 text-caption text-text-subtle">
								{item.label}
							</div>
						{:else if item.kind === "notice"}
							<p class="px-3 py-2 text-callout text-text-subtle">{item.text}</p>
						{:else if item.kind === "local"}
							{@const dp = resolvedPaths[item.repo.path] ?? item.repo.path}
							<ListOption
								layout="stack"
								selected={choice === highlightedIdx}
								onmousemove={() => (highlightedIdx = choice)}
								onclick={() => choose(item)}
							>
								<span class="text-body font-semibold truncate text-text"
									>{item.repo.name}</span
								>
								<span class="text-callout truncate text-text-muted">{dp}</span>
							</ListOption>
						{:else if item.kind === "mac"}
							{@const standing = standingOf(
								item.mac,
								asked[item.mac.name],
								nowMinute,
							)}
							<ListOption
								selected={choice === highlightedIdx}
								onmousemove={() => (highlightedIdx = choice)}
								onclick={() => choose(item)}
							>
								<StatusDot tone={standing.tone} />
								<span class="flex min-w-0 flex-1 flex-col">
									<span class="flex items-baseline gap-2">
										<span class="truncate text-body font-semibold text-text"
											>{item.mac.name}</span
										>
										<span class="truncate text-callout text-text-muted"
											>{standing.label}</span
										>
									</span>
									{#if standing.advice}
										<span class="truncate text-callout text-text-subtle"
											>{standing.advice}</span
										>
									{/if}
								</span>
								{#if standing.sharing}
									<span class="shrink-0 text-text-subtle"
										><ChevronRight size={14} /></span
									>
								{/if}
							</ListOption>
						{:else if item.kind === "there"}
							<ListOption
								layout="stack"
								selected={choice === highlightedIdx}
								onmousemove={() => (highlightedIdx = choice)}
								onclick={() => choose(item)}
							>
								<span class="text-body font-semibold truncate text-text"
									>{nameThere(item.repo)}</span
								>
								<span class="text-callout truncate text-text-muted"
									>{item.repo.path}</span
								>
							</ListOption>
						{:else}
							<ListOption
								selected={choice === highlightedIdx}
								onmousemove={() => (highlightedIdx = choice)}
								onclick={() => choose(item)}
							>
								{#if item.kind === "browse"}
									<span class="shrink-0 text-text-subtle"
										><FolderIcon size={14} /></span
									>
									<span class="truncate text-body text-text"
										>Browse folders on {item.machine}…</span
									>
								{:else if item.kind === "here"}
									<span class="shrink-0 text-text-subtle"
										><FolderGit size={14} /></span
									>
									<span class="truncate text-body font-semibold text-text"
										>Open {repositoryName(item.name)}</span
									>
								{:else if item.kind === "up"}
									<span class="shrink-0 text-text-subtle"
										><ArrowUp size={14} /></span
									>
									<span class="truncate text-body text-text-muted"
										>Up to the enclosing folder</span
									>
								{:else if item.kind === "go"}
									<span class="shrink-0 text-text-subtle"
										><FolderInput size={14} /></span
									>
									<span class="truncate text-body text-text"
										>Go to {item.path}</span
									>
								{:else if item.kind === "entry"}
									<span class="shrink-0 text-text-subtle">
										{#if item.entry.repository}
											<FolderGit size={14} />
										{:else}
											<FolderIcon size={14} />
										{/if}
									</span>
									<span
										class={[
											"truncate text-body",
											item.entry.hidden ? "text-text-muted" : "text-text",
										]}
										>{folderName(item.entry.path)}</span
									>
									{#if item.entry.repository}
										<span class="sr-only">Repository</span>
									{/if}
									<span class="ml-auto shrink-0 text-callout text-text-subtle"
										>{relativeLabel(item.entry.modified, nowMinute)}</span
									>
									{#if !item.entry.repository}
										<span class="shrink-0 text-text-subtle"
											><ChevronRight size={14} /></span
										>
									{/if}
								{/if}
							</ListOption>
						{/if}
					{/each}
				</div>
			{/if}
		{/if}
	</Dialog>
{/if}
