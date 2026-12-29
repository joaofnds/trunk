import { aa, aaa, apart, type Check, graphic, type Section } from "../audit.js";
import { Stylesheet } from "../stylesheet.js";
import { FILE_STATUSES, THREAD_STATES } from "./inks.js";
import { RAISED, SURFACE, tint } from "./surfaces.js";

const ROWS = ".keyed-list.repo-rows";
const app = Stylesheet.read("src/app.css");
const SELECTED = app.rule(ROWS).valueOf("--color-selected-row");
const SELECTED_KEY = app.rule(ROWS).valueOf("--color-selected-row-key");
const LIFTED = "--color-selected-row-key";
const LINE_COUNTS = ["--color-diff-add", "--color-diff-delete"] as const;
const MATCHED_SPACE = tint("--color-accent-strong", 45);

const COMMIT_ROW: Section = {
	title: "Commit row",
	checks: [
		aaa("muted text at rest", { ink: "--color-text-muted", on: [SURFACE] }),
		aaa("muted text under the pointer", {
			ink: "--color-text-muted",
			on: ["--color-hover"],
		}),
		aaa("muted text on the selection", {
			ink: "--color-text-muted",
			on: [SURFACE, SELECTED],
		}),
		aa("muted text on the search match shown", {
			ink: "--color-text-muted",
			on: [SURFACE, "--color-search-current"],
		}),
		aa("muted text while a search matches other rows", {
			ink: "--color-text-muted",
			on: [SURFACE],
			opacityToken: "--opacity-passed-by",
		}),
		...Array.from({ length: 8 }, (_, index) => `--lane-${index}`).map((lane) =>
			aa(`${lane} branch pill while a search matches other rows`, {
				ink: lane,
				on: [SURFACE, tint(lane, 14)],
				opacityToken: "--opacity-passed-by",
			}),
		),
	],
};

interface Selection {
	readonly fill: string;
	readonly text: string;
}

function selectionChecks(state: string, { fill, text }: Selection): Check[] {
	return [
		aaa(`label ${state}`, { ink: text, on: [SURFACE, fill] }),
		aa(`secondary text ${state}`, {
			ink: "--color-text-muted",
			on: [SURFACE, fill],
		}),
		aaa(`file filter match ${state}`, {
			ink: "--color-accent-strong",
			on: [SURFACE, fill],
		}),
		apart(`matched space ${state}`, {
			fill: [SURFACE, fill],
			beside: [SURFACE, fill, MATCHED_SPACE],
			target: 3,
		}),
		...[
			"--color-text",
			...FILE_STATUSES.map((status) => `--color-status-${status}`),
		].map((ink) =>
			aa(`${ink} file status ${state}`, {
				ink,
				on: [SURFACE, fill, tint(ink, 6)],
			}),
		),
		...THREAD_STATES.map((thread) =>
			aa(`${thread} comment count ${state}`, {
				ink: `--color-thread-${thread}`,
				on: [SURFACE, fill],
			}),
		),
		...LINE_COUNTS.map((ink) =>
			aa(`${ink} line count ${state}`, { ink, on: [SURFACE, fill] }),
		),
		graphic(`ring of the pending base ${state}`, {
			ink: "--color-warning",
			on: [SURFACE, fill],
		}),
	];
}

const SELECTION: Section = {
	title: "Selected commits and files",
	checks: [
		...selectionChecks("without the keys", {
			fill: SELECTED,
			text: "--color-text",
		}),
		...selectionChecks("with the keys", {
			fill: SELECTED_KEY,
			text: "--color-text-strong",
		}),
	],
};

const KEYED_LIST: Section = {
	title: "Selected entry of a list that has the keys",
	checks: [
		...[SURFACE, RAISED].flatMap((surface) => [
			aaa(`label on ${surface}`, {
				ink: "--color-text-strong",
				on: [surface, LIFTED],
			}),
			aa(`secondary text on ${surface}`, {
				ink: "--color-text-muted",
				on: [surface, LIFTED],
			}),
			aa(`subtle text on ${surface}`, {
				ink: "--color-text-subtle",
				on: [surface, LIFTED],
			}),
			graphic(`focus ring on ${surface}`, {
				ink: "--color-accent",
				on: [surface, LIFTED],
			}),
		]),
		...FILE_STATUSES.map((status) =>
			aa(`${status} file status`, {
				ink: `--color-status-${status}`,
				on: [SURFACE, LIFTED],
			}),
		),
		aa("file filter match", {
			ink: "--color-accent-strong",
			on: [SURFACE, LIFTED],
		}),
	],
};

const FILE_ROW: Section = {
	title: "File row",
	checks: [
		...(["deleted", "renamed"] as const).map((status) =>
			aaa(`${status} status at rest`, {
				ink: `--color-status-${status}`,
				on: [SURFACE, tint(`--color-status-${status}`, 6)],
			}),
		),
		...LINE_COUNTS.flatMap((ink) => [
			aa(`${ink} line count at rest`, { ink, on: [SURFACE] }),
			aa(`${ink} line count under the pointer`, {
				ink,
				on: ["--color-hover"],
			}),
		]),
		aaa("filter match on a selected row", {
			ink: "--color-accent-strong",
			on: ["--color-selected-row"],
		}),
		aaa("filter match under the pointer", {
			ink: "--color-accent-strong",
			on: ["--color-hover"],
		}),
		...["bg", "surface", "surface-raised", "hover", "selected-row"].map(
			(surface) =>
				apart(`matched space on ${surface}`, {
					fill: [`--color-${surface}`],
					beside: [`--color-${surface}`, MATCHED_SPACE],
					target: 3,
				}),
		),
	],
};

const DROPPED_COMMIT: Section = {
	title: "Commit a rebase drops",
	checks: ["hover", "selected-row"].flatMap((fill) => [
		aaa(`message and author on ${fill}`, {
			ink: "--color-text",
			on: [`--color-${fill}`],
			opacityToken: "--opacity-dimmed",
		}),
		aa(`date on ${fill}`, {
			ink: "--color-text-muted",
			on: [`--color-${fill}`],
			opacityToken: "--opacity-dimmed",
		}),
	]),
};

export const LISTS: readonly Section[] = [
	COMMIT_ROW,
	SELECTION,
	KEYED_LIST,
	FILE_ROW,
	DROPPED_COMMIT,
];
