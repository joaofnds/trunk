<script lang="ts">
// Slice 1 of tab groups as built, one live strip per state, so each can be
// hovered, pressed, focused from the keyboard, folded, dragged and edited
// exactly as in the app. Each scene names what to judge in it.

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

interface Scene {
	key: string;
	title: string;
	judge: string;
	names: readonly string[];
	groups: readonly TabGroup[];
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
		title: "A group among loose tabs",
		judge:
			"The band runs level from the chip to its last tab. Hover the chip: its tint deepens. Click it to fold, again to open.",
		names: ["trunk", "atlas", "atlas-web", "dotfiles"],
		groups: [group("atlas-suite", ["atlas", "atlas-web"], 0)],
		active: "trunk",
	},
	{
		key: "2",
		title: "The selected tab inside a group",
		judge: "The selected tab's frame sits inside the band.",
		names: ["trunk", "atlas", "atlas-web", "dotfiles"],
		groups: [group("atlas-suite", ["atlas", "atlas-web"], 4)],
		active: "atlas",
	},
	{
		key: "3",
		title: "A folded group",
		judge: "Only the chip is left, with how many tabs it holds.",
		names: ["trunk", "atlas", "atlas-web", "dotfiles"],
		groups: [group("atlas-suite", ["atlas", "atlas-web"], 1, { folded: true })],
		active: "trunk",
	},
	{
		key: "4",
		title: "A group without a name",
		judge: "The chip shows only the count.",
		names: ["trunk", "atlas", "dotfiles"],
		groups: [group("unnamed", ["atlas"], 5, { name: "" })],
		active: "dotfiles",
	},
	{
		key: "5",
		title: "Two groups that meet",
		judge: "A gap parts the two bands.",
		names: ["atlas", "billing", "web", "docs"],
		groups: [
			group("work", ["atlas", "billing"], 4),
			group("site", ["web", "docs"], 0),
		],
		active: "web",
	},
	{
		key: "6",
		title: "The eight colors, folded",
		judge: "Each chip's name reads against its own tint.",
		names: COLORS.map((color) => `t${color}`),
		groups: COLORS.map((color) =>
			group(COLOR_NAMES[color], [`t${color}`], color, { folded: true }),
		),
		active: "t0",
	},
	{
		key: "7",
		title: "The editor, open on a new group",
		judge:
			"Opens under the chip with the name ready to type. Right-click any chip on this page to open it there.",
		names: ["trunk", "atlas", "dotfiles"],
		groups: [group("work", ["atlas"], 2)],
		active: "trunk",
		editing: "work",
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
