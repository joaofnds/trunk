<script lang="ts">
import {
	type ConnectionStanding,
	machineConnections,
} from "../../lib/machines/machine-connections.svelte.js";
import { machineOf } from "../../lib/path.js";
import { groupLabel } from "../../lib/tabs/strip-labels.js";
import { groupName, type TabGroup } from "../../lib/tabs/tab-strip.js";
import type { TabInfo } from "../../lib/tabs/tab-types.js";
import Chip from "../../lib/ui/Chip.svelte";
import GroupName from "./GroupName.svelte";
import MachineGlyph from "./MachineGlyph.svelte";

interface Props {
	group: TabGroup;
	/** The tabs of the whole strip, the group's among them. */
	tabs: readonly TabInfo[];
	/** The machine the group stands for, if Trunk made it for one. */
	machine: string | undefined;
	/** The key of the chip's slot. */
	slotKey: string;
	tabindex: number;
	ontoggle: () => void;
	onkeydown: (event: KeyboardEvent) => void;
	onedit: () => void;
}

let {
	group,
	tabs,
	machine,
	slotKey,
	tabindex,
	ontoggle,
	onkeydown,
	onedit,
}: Props = $props();

const connections = machineConnections();

/** Worst first: a try under way turns the spinner over any tone. */
const SEVERITY: Record<ConnectionStanding["tone"], number> = {
	busy: 0,
	fault: 1,
	attention: 2,
};

const label = $derived(groupLabel(group, group.members.length));
const action = $derived(`${group.folded ? "Expand" : "Collapse"} ${label}`);

/** How each machine of the group that cannot be reached stands. */
const standings = $derived(
	Array.from(machinesOf(group)).flatMap((name) => {
		const standing = connections?.standingOf(name);
		return standing ? [{ name, standing }] : [];
	}),
);
/** The standings the chip shows. An open group's tabs show their own. */
const shown = $derived(
	standings
		.filter(({ name }) => group.folded || name === machine)
		.map(({ standing }) => standing)
		.sort((a, b) => SEVERITY[a.tone] - SEVERITY[b.tone]),
);
const worst = $derived(shown.at(0));

function machinesOf({ members }: TabGroup): Set<string> {
	const names = tabs
		.filter(({ id }) => members.includes(id))
		.map(({ repoPath }) => (repoPath ? machineOf(repoPath) : null));

	return new Set([machine, ...names].filter((name) => name != null));
}
</script>

<Chip
	tone="lane"
	{tabindex}
	aria-label={worst
		? `${label}, ${shown.map(({ says }) => says).join(" ")}`
		: label}
	aria-expanded={!group.folded}
	title={[action, ...shown.map(({ says, next }) => `${says} ${next}`)].join(
		"\n",
	)}
	data-shown={slotKey}
	onclick={ontoggle}
	onkeydown={(event) => {
		if (event.key === "Enter" && event.repeat) event.preventDefault();
		onkeydown(event);
	}}
	oncontextmenu={(event) => {
		event.preventDefault();
		onedit();
	}}
>
	<span class="inline-flex min-w-0 items-center">
		{#if machine !== undefined || standings.length > 0}
			<!-- Kept while the glyph is not, so folding leaves the name in place. -->
			<span class="inline-flex w-4 shrink-0 pr-1">
				{#if worst || machine !== undefined}
					<MachineGlyph standing={worst ?? null} />
				{/if}
			</span>
		{/if}
		<GroupName name={groupName(group) || "Unnamed group"} />
	</span>
</Chip>
