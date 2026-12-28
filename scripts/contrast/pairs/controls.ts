import { aa, aaa, graphic, type Section } from "../audit.js";
import { Stylesheet } from "../stylesheet.js";
import { GROUP, PAGE, RAISED, SURFACE } from "./surfaces.js";

const strip = Stylesheet.read("src/lib/ui/TabStrip.svelte");
const MODE = strip.rule('[role="tablist"]').valueOf("--color-selected-segment");

const TINTED = {
	accent: { ink: "--color-accent", fill: "--color-accent-bg" },
	danger: { ink: "--color-danger", fill: "--color-danger-bg" },
	success: { ink: "--color-success", fill: "--color-success-bg" },
	warning: { ink: "--color-warning", fill: "--color-warning-bg" },
	incoming: {
		ink: "--color-merge-incoming",
		fill: "--color-merge-incoming-bg",
	},
};

const BUTTONS: Section = {
	title: "Buttons",
	checks: [
		...Object.entries(TINTED).flatMap(([variant, { ink, fill }]) =>
			[SURFACE, RAISED].flatMap((surface) => [
				aaa(`${variant} label on ${surface}`, { ink, on: [surface, fill] }),
				aa(`${variant} label under the pointer on ${surface}`, {
					ink,
					on: [surface, `${fill}-hover`],
				}),
				aa(`${variant} label while pressed on ${surface}`, {
					ink,
					on: [surface, `${fill}-pressed`],
				}),
			]),
		),
		...["", "-strong", "-pressed"].map((state) =>
			aaa(`primary label on --color-accent${state}`, {
				ink: "--color-on-accent",
				on: [`--color-accent${state}`],
			}),
		),
		aaa("danger label", {
			ink: "--color-danger",
			on: [SURFACE, "--color-danger-bg"],
		}),
		aaa("danger label on an operation's banner", {
			ink: "--color-danger",
			on: [SURFACE, "--color-banner-info-bg", "--color-danger-bg"],
		}),
		aaa("pressed toggle's label", {
			ink: "--color-text-strong",
			on: [SURFACE, "--color-selected-segment"],
		}),
		aa("resting segment's label", { ink: "--color-text-subtle", on: [PAGE] }),
		aaa("segment's label under the pointer", {
			ink: "--color-text",
			on: [PAGE],
		}),
		aaa("selected segment's label", {
			ink: "--color-text-strong",
			on: [PAGE, MODE],
		}),
	],
};

const CHIP: Section = {
	title: "Chip",
	checks: ["", "-hover"].flatMap((state) => [
		aaa(`neutral${state} label`, {
			ink: "--color-text",
			on: [SURFACE, `--color-muted-bg${state}`],
		}),
		aaa(`accent${state} label`, {
			ink: "--color-accent-strong",
			on: [SURFACE, `--color-chip-accent-bg${state}`],
		}),
		aaa(`accent${state} label on the merge banner`, {
			ink: "--color-accent-strong",
			on: [
				SURFACE,
				"--color-banner-warning-bg",
				`--color-chip-accent-bg${state}`,
			],
		}),
		aaa(`accent${state} label on the staging header`, {
			ink: "--color-accent-strong",
			on: [RAISED, `--color-chip-accent-bg${state}`],
		}),
	]),
};

/** The off track stands 1.4:1 off the group, so the thumb is what marks a switch
 *  and where it rests its state. WCAG 1.4.11 exempts a disabled one. */
const SWITCH: Section = {
	title: "Switch",
	checks: [
		graphic("thumb on the group", { ink: "--color-text-strong", on: [GROUP] }),
		graphic("thumb on the off track", {
			ink: "--color-text-strong",
			on: ["--color-border-strong"],
		}),
		graphic("thumb on the on track", {
			ink: "--color-text-strong",
			on: ["--color-accent-deep"],
		}),
		graphic("on track on the group", {
			ink: "--color-accent-deep",
			on: [GROUP],
		}),
		graphic("focus ring on the group", { ink: "--color-accent", on: [GROUP] }),
	],
};

const SETTINGS: Section = {
	title: "Settings",
	checks: [
		aaa("group's title", { ink: "--color-text-strong", on: [RAISED] }),
		aaa("row's label", { ink: "--color-text-strong", on: [GROUP] }),
		aaa("row's detail", { ink: "--color-text-muted", on: [GROUP] }),
		aaa("status sentence", { ink: "--color-text", on: [GROUP] }),
		graphic("on dot", { ink: "--color-success", on: [GROUP] }),
		graphic("off dot", { ink: "--color-text-subtle", on: [GROUP] }),
		graphic("attention dot", { ink: "--color-warning", on: [GROUP] }),
		graphic("fault dot", { ink: "--color-danger", on: [GROUP] }),
		graphic("spinner", { ink: "--color-accent", on: [GROUP] }),
		graphic("fold's chevron on the window", {
			ink: "--color-text-muted",
			on: [RAISED],
		}),
	],
};

const FIELDS: Section = {
	title: "Text fields",
	checks: [
		...[PAGE, RAISED].flatMap((surface) => [
			aaa(`text on ${surface}`, { ink: "--color-text", on: [surface] }),
			aaa(`placeholder on ${surface}`, {
				ink: "--color-text-muted",
				on: [surface],
			}),
		]),
		aaa("title's text", { ink: "--color-text-strong", on: [PAGE] }),
		graphic("frame of a field whose text is refused", {
			ink: "--color-danger",
			on: [PAGE],
		}),
		...[PAGE, SURFACE, RAISED].flatMap((surface) => [
			aaa(`read-only text on ${surface}`, {
				ink: "--color-text",
				on: [surface, "--color-muted-bg"],
			}),
			graphic(`focus ring of a read-only field on ${surface}`, {
				ink: "--color-accent",
				on: [surface, "--color-muted-bg"],
			}),
		]),
		aaa("finder's placeholder and count", {
			ink: "--color-text-muted",
			on: ["--color-surface-chip"],
		}),
	],
};

const FLOATING: Section = {
	title: "Menus, panels and toasts",
	checks: [
		aaa("text", { ink: "--color-text", on: [RAISED] }),
		aaa("muted text", { ink: "--color-text-muted", on: [RAISED] }),
		aa("error", { ink: "--color-danger", on: [RAISED] }),
		aaa("menu item's label under the pointer", {
			ink: "--color-text-strong",
			on: ["--color-hover"],
		}),
		graphic("toast's mark for what went well", {
			ink: "--color-success",
			on: [RAISED],
		}),
	],
};

const PROGRESS: Section = {
	title: "Progress and scrollbars",
	checks: [
		graphic("bar's fill on its track", {
			ink: "--color-accent",
			on: [RAISED, "--color-muted-bg"],
		}),
		...[PAGE, SURFACE, RAISED].map((surface) =>
			graphic(`ring's arc on ${surface}`, {
				ink: "--color-accent",
				on: [surface],
			}),
		),
		...[PAGE, SURFACE, RAISED].map((surface) =>
			graphic(`scrollbar's thumb on ${surface}`, {
				ink: "--color-scrollbar-thumb",
				on: [surface],
			}),
		),
	],
};

export const CONTROLS: readonly Section[] = [
	BUTTONS,
	CHIP,
	SWITCH,
	SETTINGS,
	FIELDS,
	FLOATING,
	PROGRESS,
];
