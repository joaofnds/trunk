<script lang="ts">
// Slice 3 of tab groups as built: machine groups, one live strip per state, so
// each chip can be hovered, pressed, focused from the keyboard, folded and
// edited exactly as in the app. The buttons under a strip set how each of its
// machines stands, as the app hears it from the network. Each scene names what
// to judge in it.

import TabsSection from "../../components/TabsSection.svelte";
import { MachineConnections } from "../../lib/machine-connections.svelte.js";
import type { MachineGroup } from "../../lib/machine-groups.js";
import { getScheduler } from "../../lib/scheduler.js";
import type { LaneColor, TabGroup } from "../../lib/tab-groups.js";
import Button from "../../lib/ui/Button.svelte";
import LiveStrip from "./LiveStrip.svelte";

function group(
	id: string,
	members: readonly string[],
	color: LaneColor,
	extra: Partial<TabGroup> = {},
): TabGroup {
	return { id, name: id, color, folded: false, members, ...extra };
}

/** The group Trunk made for `machine`, holding `members`. */
function machineGroup(
	machine: string,
	members: readonly string[],
	color: LaneColor,
	extra: Partial<TabGroup> = {},
): { group: TabGroup; machine: MachineGroup } {
	return {
		group: group(machine, members, color, extra),
		machine: { machine, group: machine, color },
	};
}

type Stands = "connected" | "not connected" | "needs a change" | "trying";
const STANDS: readonly Stands[] = [
	"connected",
	"not connected",
	"needs a change",
	"trying",
];

interface Scene {
	key: string;
	title: string;
	judge: string;
	names: readonly string[];
	groups: readonly TabGroup[];
	machines: readonly MachineGroup[];
	active: string;
	/** Each machine the buttons set, with how it stands at first. */
	start: Readonly<Record<string, Stands>>;
	editing?: string;
}

const delta = machineGroup("delta", ["atlas@delta", "notes@delta"], 4);
const foldedDelta = machineGroup("delta", ["atlas@delta", "notes@delta"], 4, {
	folded: true,
});
const mixedDelta = machineGroup("delta", ["atlas@delta", "web@echo"], 4);

const SCENES: readonly Scene[] = [
	{
		key: "1",
		title: "A machine's group, connected",
		judge:
			"The chip leads with the Monitor glyph in the muted text color, then the machine's name. Its tabs show their folders alone. Hover a tab: its tooltip is the full path on the machine. Hover, press and Tab onto the chip as you would any chip.",
		names: ["trunk", "atlas@delta", "notes@delta", "dotfiles"],
		groups: [delta.group],
		machines: [delta.machine],
		active: "trunk",
		start: { delta: "connected" },
	},
	{
		key: "2",
		title: "A machine's group whose machine is not connected",
		judge:
			"The glyph turns amber, red once the machine needs a change, and becomes the spinner while a try runs. The name beside it stays in the chip's color. Hover the chip: its tooltip says how the machine stands and what to do.",
		names: ["trunk", "atlas@delta", "notes@delta", "dotfiles"],
		groups: [delta.group],
		machines: [delta.machine],
		active: "trunk",
		start: { delta: "not connected" },
	},
	{
		key: "3",
		title: "A machine's group, folded",
		judge:
			"The folded chip keeps the glyph and adds the count. Set delta to each state: the glyph follows it. Click the chip to open the group.",
		names: ["trunk", "atlas@delta", "notes@delta", "dotfiles"],
		groups: [foldedDelta.group],
		machines: [foldedDelta.machine],
		active: "trunk",
		start: { delta: "needs a change" },
	},
	{
		key: "4",
		title: "A folded project group with tabs on two machines",
		judge:
			"With both machines connected the chip shows no glyph. Take one off: the Monitor glyph appears in its tone. Take both off: the worse tone wins, red over amber, and the spinner over both while a try runs. Open the group: the chip drops the glyph, and each tab shows its own machine.",
		names: ["trunk", "atlas@delta", "web@echo", "dotfiles"],
		groups: [group("work", ["atlas@delta", "web@echo"], 2, { folded: true })],
		machines: [],
		active: "trunk",
		start: { delta: "not connected", echo: "connected" },
	},
	{
		key: "5",
		title: "Another machine's tab inside a machine's group",
		judge:
			"atlas shows its folder alone, since the chip names delta. web is on echo, so it keeps its glyph and echo's name.",
		names: ["trunk", "atlas@delta", "web@echo"],
		groups: [mixedDelta.group],
		machines: [mixedDelta.machine],
		active: "trunk",
		start: { delta: "connected", echo: "connected" },
	},
	{
		key: "6",
		title: "A tab moved out of its machine's group",
		judge:
			"notes stands outside delta's group, so it keeps the glyph and the machine's name, and the glyph follows delta's state there too.",
		names: ["trunk", "atlas@delta", "notes@delta"],
		groups: [group("delta", ["atlas@delta"], 4)],
		machines: [{ machine: "delta", group: "delta", color: 4 }],
		active: "trunk",
		start: { delta: "connected" },
	},
	{
		key: "7",
		title: "A machine's group in the editor",
		judge:
			"The editor opens under the machine's chip as under any chip. Rename it or recolor it: the chip keeps its glyph. Close Group leaves a hollow chip with no glyph.",
		names: ["trunk", "atlas@delta", "notes@delta"],
		groups: [delta.group],
		machines: [delta.machine],
		active: "atlas@delta",
		start: { delta: "connected" },
		editing: "delta",
	},
];

/** Never answers, so a try asked for stays under way until set otherwise. */
const neverAnswers = () => new Promise<void>(() => {});

const scheduler = getScheduler();
const connectionsOf = new Map(
	SCENES.map((scene) => {
		const connections = new MachineConnections(scheduler, neverAnswers);
		for (const [machine, stands] of Object.entries(scene.start))
			set(connections, machine, stands);
		return [scene.key, connections];
	}),
);

let shown = $state<Record<string, Record<string, Stands>>>(
	Object.fromEntries(SCENES.map((scene) => [scene.key, { ...scene.start }])),
);

function set(connections: MachineConnections, machine: string, stands: Stands) {
	connections.heard({
		machine,
		connected: true,
		reason: "",
		needs_a_change: false,
	});
	if (stands === "connected") return;

	connections.heard({
		machine,
		connected: false,
		reason: "it could not be reached",
		needs_a_change: stands === "needs a change",
	});
	if (stands === "trying") connections.retry(machine);
}

function choose(scene: Scene, machine: string, stands: Stands) {
	const connections = connectionsOf.get(scene.key);
	if (connections === undefined) return;

	set(connections, machine, stands);
	shown[scene.key] = { ...shown[scene.key], [machine]: stands };
}
</script>

<main class="flex flex-col gap-6 text-text">
	{#each SCENES as scene (scene.key)}
		<section class="flex flex-col gap-2">
			<h2 class="text-body font-semibold text-text-strong">
				{scene.key}. {scene.title}
			</h2>
			<p class="text-callout text-text-muted">{scene.judge}</p>
			<LiveStrip
				names={scene.names}
				groups={scene.groups}
				machines={scene.machines}
				connections={connectionsOf.get(scene.key)}
				active={scene.active}
				editing={scene.editing ?? null}
			/>
			{#each Object.keys(scene.start) as machine (machine)}
				<div class="flex items-center gap-2 text-callout text-text-muted">
					<span class="machine-name"
						>{machine}: {shown[scene.key]?.[machine]}</span
					>
					{#each STANDS as stands (stands)}
						<Button size="sm" onclick={() => choose(scene, machine, stands)}
							>{stands}</Button
						>
					{/each}
				</div>
			{/each}
			{#if scene.editing}
				<div class="editor-room"></div>
			{/if}
		</section>
	{/each}
	<section class="flex flex-col gap-2">
		<h2 class="text-body font-semibold text-text-strong">
			8. Settings, Tabs
		</h2>
		<p class="text-callout text-text-muted">
			The row as Settings draws it. This page has no app behind it, so the
			switch cannot save here.
		</p>
		<TabsSection />
	</section>
</main>

<style>
/* The editor floats under its chip, so the page keeps room for it below. */
.editor-room {
	block-size: calc(60 * var(--u));
}

.machine-name {
	min-inline-size: calc(36 * var(--u));
}
</style>
