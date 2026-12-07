<script lang="ts">
// Slice 2 of tab groups as built: closed groups, one live strip per state, so
// each can be hovered, pressed, focused from the keyboard, reopened, dragged
// around and edited exactly as in the app. Each scene names what to judge in
// it. In the app a right-click on a closed chip opens a menu with Reopen Group
// and Forget Group; this page has no native menus, so there it forgets.

import type { LaneColor, TabGroup } from "../../lib/tab-groups.js";
import LiveStrip from "./LiveStrip.svelte";

function group(
	id: string,
	members: readonly string[],
	color: LaneColor,
	extra: Partial<TabGroup> = {},
): TabGroup {
	return { id, name: id, color, folded: false, members, ...extra };
}

interface Closed {
	readonly id: string;
	readonly name: string;
	readonly color: LaneColor;
	readonly after: string | null;
	readonly tabs: readonly string[];
}

function closed(
	id: string,
	tabs: readonly string[],
	color: LaneColor,
	after: string | null,
): Closed {
	return { id, name: id, color, after, tabs };
}

interface Scene {
	key: string;
	title: string;
	judge: string;
	names: readonly string[];
	groups: readonly TabGroup[];
	closed: readonly Closed[];
	active: string;
	editing?: string;
}

const COLORS: readonly LaneColor[] = [0, 1, 2, 3, 4, 5, 6, 7];
const COLOR_NAMES = [
	"blue",
	"orange",
	"pink",
	"purple",
	"green",
	"cyan",
	"teal",
	"grey",
];

const SCENES: readonly Scene[] = [
	{
		key: "1",
		title: "A closed group between open tabs",
		judge:
			"The closed chip keeps its group's color as a ring with no fill and no band, beside an open group drawn as before. Hover it: a faint tint, fainter than the open chip at rest. Click it to reopen its tabs after it, the first one selected.",
		names: ["trunk", "web", "docs", "dotfiles"],
		groups: [group("site", ["web", "docs"], 0)],
		closed: [closed("atlas-suite", ["atlas", "atlas-web"], 4, "trunk")],
		active: "trunk",
	},
	{
		key: "2",
		title: "Close Group in the editor",
		judge:
			"Close Group sits beside Ungroup. Press it: the group's tabs go, a hollow chip stays where the group stood, and the tab to its right is selected.",
		names: ["trunk", "atlas", "atlas-web", "dotfiles"],
		groups: [group("atlas-suite", ["atlas", "atlas-web"], 2)],
		closed: [],
		active: "atlas",
		editing: "atlas-suite",
	},
	{
		key: "3",
		title: "The chip holds its place",
		judge:
			"Drag atlas away, or close it: the chip stays where it is. Drag a tab to just before the chip: it lands before it. The chip itself does not drag.",
		names: ["trunk", "atlas", "dotfiles", "notes"],
		groups: [],
		closed: [closed("billing", ["ledger", "invoices", "payouts"], 1, "atlas")],
		active: "trunk",
	},
	{
		key: "4",
		title: "Closed groups at the start and side by side",
		judge:
			"Two closed chips in a row keep a gap between them, and one at the strip's start lines up with the strip's edge as a tab would.",
		names: ["trunk", "dotfiles"],
		groups: [],
		closed: [
			closed("work", ["atlas"], 3, null),
			closed("play", ["games", "music"], 5, "work"),
		],
		active: "trunk",
	},
	{
		key: "5",
		title: "A closed group without a name",
		judge: "The chip shows only the count, in its ring.",
		names: ["trunk", "dotfiles"],
		groups: [],
		closed: [{ ...closed("unnamed", ["atlas", "web"], 6, "trunk"), name: "" }],
		active: "trunk",
	},
	{
		key: "6",
		title: "The eight colors, closed",
		judge: "Each ring and name reads against the strip.",
		names: ["trunk"],
		groups: [],
		closed: COLORS.map((color) =>
			closed(
				COLOR_NAMES[color],
				[`t${color}`],
				color,
				color === 0 ? "trunk" : COLOR_NAMES[color - 1],
			),
		),
		active: "trunk",
	},
];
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
				closed={scene.closed}
				active={scene.active}
				editing={scene.editing ?? null}
			/>
			{#if scene.editing}
				<div class="editor-room"></div>
			{/if}
		</section>
	{/each}
</main>

<style>
/* The editor floats under its chip, so the page keeps room for it below. */
.editor-room {
	block-size: calc(60 * var(--u));
}
</style>
