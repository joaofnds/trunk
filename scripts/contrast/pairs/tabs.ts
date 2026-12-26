import { aa, aaa, apart, graphic, type Section, type Stack } from "../audit.js";
import { Stylesheet } from "../stylesheet.js";
import { PAGE, SURFACE, tint } from "./surfaces.js";

const bar = Stylesheet.read("src/components/tabs/TabBar.svelte");
const repositoryTab = Stylesheet.read(
	"src/components/tabs/RepositoryTab.svelte",
);
const chip = Stylesheet.read("src/lib/ui/Chip.svelte");

/** The open tab's fill stands 1.06:1 off the bar and its edge 1.5:1, short of the
 *  3:1 a state mark needs, so its label's medium weight is what tells it apart. */
const TAB: Section = {
	title: "Repository tab",
	checks: [
		aaa("resting label", { ink: "--color-text-muted", on: [SURFACE] }),
		aaa("label under the pointer", {
			ink: "--color-text",
			on: [SURFACE, tint("--color-hover", 35)],
		}),
		aaa("open label", {
			ink: "--color-text-strong",
			on: ["--color-surface-chip"],
		}),
		...Object.entries({
			resting: SURFACE,
			open: "--color-surface-chip",
		}).flatMap(([state, surface]) => [
			graphic(`dirty dot or a machine being tried, on the ${state} tab`, {
				ink: "--color-accent",
				on: [surface],
			}),
			graphic(`machine retrying by itself, on the ${state} tab`, {
				ink: "--color-warning",
				on: [surface],
			}),
			graphic(`machine that needs a change, on the ${state} tab`, {
				ink: "--color-danger",
				on: [surface],
			}),
		]),
	],
};

const RAIL = bar.rule(".group-rail").valueOf("--color-group-rail");
const DRAGGED = bar
	.rule(".strip-slot[data-carried][data-group]")
	.valueOf("background-color");
const TAB_HOVER = repositoryTab.rule(".tab-item:hover").valueOf("background");
const CHIP_HOVERS = {
	open: chip.rule(".chip-lane-hover:hover").valueOf("background"),
	folded: chip
		.rule('.chip-lane-hover[aria-expanded="false"]:hover')
		.valueOf("background"),
	closed: chip.rule(".chip-hollow-hover:hover").valueOf("background"),
};

function laneSection(lane: string): Section {
	const inLane = (paint: string) => paint.replaceAll("var(--lane)", lane);
	const dragged: Stack = [SURFACE, inLane(DRAGGED)];
	const hovered: Stack = [...dragged, TAB_HOVER];

	return {
		title: `Repository tab group in ${lane}`,
		checks: [
			apart("rail", {
				fill: [SURFACE, inLane(RAIL)],
				beside: [SURFACE],
				target: 3,
			}),
			apart("rail while dragged", {
				fill: [...dragged, inLane(RAIL)],
				beside: dragged,
				target: 3,
			}),
			aaa("tab label while dragged", {
				ink: "--color-text-muted",
				on: dragged,
			}),
			aaa("tab label under the pointer while dragged", {
				ink: "--color-text",
				on: hovered,
			}),
			...["accent", "warning", "danger"].map((tone) =>
				graphic(`${tone} mark on a tab while dragged`, {
					ink: `--color-${tone}`,
					on: hovered,
				}),
			),
			aa("open group's label", {
				ink: lane,
				on: [...dragged, inLane(CHIP_HOVERS.open)],
			}),
			aa("folded group's label", {
				ink: lane,
				on: [...dragged, inLane(CHIP_HOVERS.folded)],
			}),
			aa("closed group's label", {
				ink: lane,
				on: [SURFACE, inLane(CHIP_HOVERS.closed)],
			}),
		],
	};
}

const MACHINE: Section = {
	title: "What is said of a machine that is not connected",
	checks: [
		aaa("sentence", { ink: "--color-text", on: [PAGE] }),
		aaa("reason", { ink: "--color-text-muted", on: [PAGE] }),
		graphic("spinner", { ink: "--color-accent", on: [PAGE] }),
		...[PAGE, SURFACE].flatMap((surface) => [
			graphic(`retrying dot on ${surface}`, {
				ink: "--color-warning",
				on: [surface],
			}),
			graphic(`fault dot on ${surface}`, {
				ink: "--color-danger",
				on: [surface],
			}),
		]),
	],
};

export const TABS: readonly Section[] = [
	TAB,
	...Array.from({ length: 8 }, (_, index) => laneSection(`--lane-${index}`)),
	MACHINE,
];
