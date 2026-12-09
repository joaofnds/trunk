<script lang="ts">
// Reviews the Machines surface of #272 live: pick where it lives, compose its
// lists, set how each Mac stands, and drive it with the keys and the pointer
// over mock Macs. Every control is the app's own primitive.

import Monitor from "@lucide/svelte/icons/monitor";
import Button from "../../lib/ui/Button.svelte";
import ButtonGroup from "../../lib/ui/ButtonGroup.svelte";
import Chip from "../../lib/ui/Chip.svelte";
import ListOption from "../../lib/ui/ListOption.svelte";
import StatusDot from "../../lib/ui/StatusDot.svelte";
import Switch from "../../lib/ui/Switch.svelte";
import ItemRow from "./ItemRow.svelte";
import Lister from "./Lister.svelte";
import {
	LOCAL_RECENTS,
	MACHINES,
	REPOSITORIES,
	STANDINGS,
	START_STANDINGS,
	standing,
} from "./mock.js";
import type {
	Composition,
	Detail,
	MacsAt,
	View,
	WorktreeLayout,
} from "./model.js";

type Surface = "picker" | "window" | "welcome";

const SURFACES: readonly [Surface, string][] = [
	["picker", "A. Inside Cmd+R"],
	["window", "B. Machines window"],
	["welcome", "C. Empty window"],
];
const WORKTREES: readonly [WorktreeLayout, string][] = [
	["nested", "Under each repository"],
	["folded", "Folded"],
	["newest-first", "Newest first, on top"],
];
const DETAILS: readonly [Detail, string][] = [
	["path", "Path"],
	["branch", "Branch"],
	["both", "Both"],
];
const MACS_AT: readonly [MacsAt, string][] = [
	["below", "Below recents"],
	["above", "Above recents"],
];
const SHORT: Readonly<Record<string, string>> = {
	sharing: "Sharing",
	asking: "Asking",
	"not-sharing": "Not sharing",
	older: "Older Trunk",
	"no-answer": "No answer",
	offline: "Offline",
};

let surface = $state<Surface>("picker");
let worktrees = $state<WorktreeLayout>("newest-first");
let detail = $state<Detail>("both");
let macsAt = $state<MacsAt>("below");
let showHidden = $state(false);
let standings = $state<Record<string, string>>({ ...START_STANDINGS });
let opened = $state<string[]>([]);
let pickerView = $state<View>({ kind: "all" });
let chosenMachine = $state(MACHINES[0]);
let windowView = $state<View>({ kind: "machine", machine: MACHINES[0] });

const composition = $derived<Composition>({
	worktrees,
	detail,
	macsAt,
	showHidden,
});
const chosenStands = $derived(standing(standings[chosenMachine]));

interface Option {
	name: string;
	pressed: boolean;
	pick: () => void;
}

/** One segmented control's buttons, each pressed while it is the value. */
function options<T extends string>(
	choices: readonly [T, string][],
	value: T,
	set: (value: T) => void,
): Option[] {
	return choices.map(([key, name]) => ({
		name,
		pressed: value === key,
		pick: () => set(key),
	}));
}

function open(tab: string) {
	opened = [tab, ...opened.filter((t) => t !== tab)].slice(0, 6);
}

function chooseInWindow(machine: string) {
	chosenMachine = machine;
	windowView = { kind: "machine", machine };
}

function allOn(machine: string) {
	surface = "picker";
	pickerView = { kind: "machine", machine };
}
</script>

{#snippet choice(label: string, buttons: readonly Option[])}
	<div class="flex flex-col items-start gap-1">
		<span class="text-caption text-text-subtle">{label}</span>
		<ButtonGroup size="sm">
			{#each buttons as option (option.name)}
				<Button
					joined
					size="sm"
					variant="ghost"
					aria-pressed={option.pressed}
					onclick={option.pick}
					>{option.name}</Button
				>
			{/each}
		</ButtonGroup>
	</div>
{/snippet}

<main class="flex flex-col gap-6 rounded bg-bg p-6 text-text">
	<header class="flex flex-col gap-1">
		<h1 class="text-title font-semibold">Machines review</h1>
		<p class="text-callout text-text-muted">
			Mock Macs. Type to filter, arrows move, Enter opens or goes in, Right
			unfolds, Backspace goes back. Opening adds a tab to the strip below.
		</p>
	</header>

	<section
		class="flex flex-col gap-4 rounded border border-border bg-surface p-4"
	>
		{@render choice(
			"Where it lives",
			options(SURFACES, surface, (v) => (surface = v)),
		)}
		<div class="flex flex-wrap gap-4">
			{@render choice(
				"Agent worktrees",
				options(WORKTREES, worktrees, (v) => (worktrees = v)),
			)}
			{@render choice(
				"Under a repository's name",
				options(DETAILS, detail, (v) => (detail = v)),
			)}
			{#if surface === "picker"}
				{@render choice(
					"Macs in Cmd+R",
					options(MACS_AT, macsAt, (v) => (macsAt = v)),
				)}
			{/if}
			<div class="flex flex-col gap-1">
				<span class="text-caption text-text-subtle">Hidden folders</span>
				<span class="flex h-control-sm items-center gap-2 text-callout"
					><Switch
						label="Show hidden folders"
						checked={showHidden}
						onchange={(on) => (showHidden = on)}
					/>
					{showHidden ? "Shown" : "Hidden"}</span
				>
			</div>
		</div>
		<div class="flex flex-col gap-2">
			<span class="text-caption text-text-subtle">How each Mac stands</span>
			<div class="standings grid items-center gap-x-3 gap-y-2">
				{#each MACHINES as machine (machine)}
					<span class="flex items-center gap-2 text-callout"
						><StatusDot tone={standing(standings[machine]).tone} />
						{machine}</span
					>
					<ButtonGroup size="xs">
						{#each STANDINGS as s (s.key)}
							<Button
								joined
								size="xs"
								variant="ghost"
								aria-pressed={standings[machine] === s.key}
								onclick={() => (standings[machine] = s.key)}
								>{SHORT[s.key]}</Button
							>
						{/each}
					</ButtonGroup>
				{/each}
			</div>
		</div>
	</section>

	<section class="flex flex-col gap-3">
		<div class="flex min-h-control-sm flex-wrap items-center gap-2">
			<span class="text-caption text-text-subtle">Tabs opened</span>
			{#each opened as tab, index (tab)}
				<Chip variant="label" tone={index === 0 ? "accent" : "neutral"}
					>{#if tab.includes(" · ")}
						<Monitor size={12} />
					{/if}{tab}</Chip
				>
			{:else}
				<span class="text-callout text-text-subtle">none yet</span>
			{/each}
		</div>

		<div
			class="flex min-h-dialog-min justify-center rounded border border-border bg-surface p-6"
		>
			{#if surface === "picker"}
				<div
					class="keyed-list h-fit w-dialog-max max-w-full overflow-hidden rounded border border-border bg-surface-raised"
				>
					<Lister
						bind:view={pickerView}
						root={{ kind: "all" }}
						{composition}
						{standings}
						onopen={open}
					/>
				</div>
			{:else if surface === "window"}
				<div
					class="flex h-fit w-full overflow-hidden rounded border border-border bg-surface-raised"
				>
					<div
						role="listbox"
						aria-label="Your Macs"
						class="keyed-list flex w-dialog-min shrink-0 flex-col border-r border-border py-1"
					>
						<div class="px-3 pt-3 pb-1 text-caption text-text-subtle"
							>Your Macs</div
						>
						{#each MACHINES as machine (machine)}
							<ItemRow
								item={{ kind: "machine", machine }}
								{composition}
								{standings}
								selected={machine === chosenMachine}
								onchoose={() => chooseInWindow(machine)}
								onpoint={() => {}}
								onfold={() => {}}
							/>
						{/each}
					</div>
					<div class="keyed-list flex min-w-0 flex-1 flex-col">
						{#if chosenStands.sharing}
							{#key chosenMachine}
								<Lister
									bind:view={windowView}
									root={{ kind: "machine", machine: chosenMachine }}
									{composition}
									{standings}
									onopen={open}
								/>
							{/key}
						{:else}
							<div
								class="flex flex-col items-center gap-2 px-6 py-6 text-center"
							>
								<StatusDot tone={chosenStands.tone} />
								<p class="text-body font-semibold"
									>{chosenMachine} · {chosenStands.label}</p
								>
								{#if chosenStands.advice}
									<p class="text-callout text-text-muted"
										>{chosenStands.advice}</p
									>
								{/if}
							</div>
						{/if}
					</div>
				</div>
			{:else}
				<div class="grid w-full grid-cols-2 gap-6">
					<div class="flex flex-col gap-1">
						<h2 class="px-3 text-callout font-semibold text-text-muted"
							>On this Mac</h2
						>
						{#each LOCAL_RECENTS as recent (recent.name)}
							<ListOption
								layout="stack"
								highlight="hover"
								onclick={() => open(recent.name)}
							>
								<span class="truncate text-body font-semibold"
									>{recent.name}</span
								>
								<span class="truncate text-callout text-text-muted"
									>{recent.path}</span
								>
							</ListOption>
						{/each}
					</div>
					<div class="flex flex-col gap-1">
						<h2 class="px-3 text-callout font-semibold text-text-muted"
							>On your other Macs</h2
						>
						{#each MACHINES as machine (machine)}
							{@const stands = standing(standings[machine])}
							<div class="flex items-center gap-2 px-3 pt-2">
								<StatusDot tone={stands.tone} />
								<span class="text-body font-semibold">{machine}</span>
								<span class="truncate text-callout text-text-muted"
									>{stands.label}</span
								>
							</div>
							{#if stands.sharing}
								{#each (REPOSITORIES[machine] ?? []).slice(
									0,
									3,
								) as repo (repo.path)}
									<ListOption
										highlight="hover"
										onclick={() => open(`${repo.name} · ${machine}`)}
									>
										<span class="w-2 shrink-0"></span>
										<span class="truncate text-body">{repo.name}</span>
										<span class="ml-auto truncate text-callout text-text-muted"
											>{repo.branch}</span
										>
									</ListOption>
								{/each}
								<ListOption highlight="hover" onclick={() => allOn(machine)}>
									<span class="w-2 shrink-0"></span>
									<span class="text-callout text-accent"
										>All on {machine}…</span
									>
								</ListOption>
							{:else if stands.advice}
								<p class="px-3 pl-6 text-callout text-text-subtle"
									>{stands.advice}</p
								>
							{/if}
						{/each}
					</div>
				</div>
			{/if}
		</div>
	</section>
</main>

<style>
.standings {
	grid-template-columns: max-content max-content;
}
</style>
