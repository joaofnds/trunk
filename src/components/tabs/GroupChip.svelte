<script lang="ts">
import {
	type ConnectionStanding,
	machineConnections,
} from "../../lib/machines/machine-connections.svelte.js";
import { machineOf } from "../../lib/path.js";
import { groupLabel } from "../../lib/tabs/strip-labels.js";
import type { TabInfo } from "../../lib/tabs/tab-info.js";
import { groupName, type TabGroup } from "../../lib/tabs/tab-strip.js";
import Chip from "../../lib/ui/Chip.svelte";
import GroupName from "./GroupName.svelte";
import MachineGlyph from "./MachineGlyph.svelte";

interface Props {
	group: TabGroup;
	tabs: readonly TabInfo[];
	machine: string | undefined;
	slotKey: string;
	tabindex: number;
	ontoggle: () => void;
	onkeydown: (event: KeyboardEvent) => void;
	onedit: () => void;
}

const {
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

/** The lowest is shown first. */
const TONE_ORDER: Record<ConnectionStanding["tone"], number> = {
	busy: 0,
	fault: 1,
	attention: 2,
};

const label = $derived(groupLabel(group, group.members.length));
const action = $derived(`${group.folded ? "Expand" : "Collapse"} ${label}`);

const standings = $derived(
	Array.from(machinesOf(group)).flatMap((name) => {
		const standing = connections?.standingOf(name);
		return standing ? [{ name, standing }] : [];
	}),
);
const shown = $derived(
	standings
		.filter(({ name }) => group.folded || name === machine)
		.map(({ standing }) => standing)
		.sort((one, other) => TONE_ORDER[one.tone] - TONE_ORDER[other.tone]),
);
const leading = $derived(shown.at(0));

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
	aria-label={leading
		? `${label}, ${shown.map(({ says }) => says).join(" ")}`
		: label}
	aria-expanded={!group.folded}
	tooltip={[action, ...shown.map(({ says, next }) => `${says} ${next}`)].join(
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
				{#if leading || machine !== undefined}
					<MachineGlyph standing={leading ?? null} />
				{/if}
			</span>
		{/if}
		<GroupName name={groupName(group) || "Unnamed group"} />
	</span>
</Chip>
