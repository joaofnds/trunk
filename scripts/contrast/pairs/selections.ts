import { aa, apart, type Check, type Section, type Stack } from "../audit.js";
import { SYNTAX } from "./inks.js";
import { COMMIT_LINK } from "./links.js";
import { CARD, LINE_TINTS, PAGE, RAISED, SURFACE, tint } from "./surfaces.js";

/** Every ink stays AA over the band, and the band takes what is left: no
 *  translucent fill stands 3:1 off these lines while the syntax hues it keeps
 *  stay AA. docs/decisions/2026-12-10-text-selection-paint.md */
export const SELECTIONS = {
	active: { fill: "--color-selection", stands: 1.4 },
	inactive: { fill: "--color-selection-inactive", stands: 1.25 },
} as const;
type SelectionState = keyof typeof SELECTIONS;

const LINES: readonly (readonly [string, Stack])[] = [
	...Object.entries(LINE_TINTS).map(
		([line, tints]) => [line, [SURFACE, ...tints]] as const,
	),
	["merge current", [PAGE, "--color-merge-current-line"]],
	["merge incoming", [PAGE, "--color-merge-incoming-line"]],
	["code fence", [PAGE, "--color-muted-bg"]],
];

const REPLY: Stack = [CARD, tint("--color-accent-alt", 6)];

const PASSAGES: readonly (readonly [string, string, Stack])[] = [
	["commit reference in prose", COMMIT_LINK, REPLY],
	[
		"commit reference in inline code",
		COMMIT_LINK,
		[...REPLY, "--color-surface-chip"],
	],
	[
		"commit reference in fenced code",
		COMMIT_LINK,
		[...REPLY, "--color-muted-bg"],
	],
	["stale add excerpt", "--color-text-subtle", [PAGE, ...LINE_TINTS.add]],
	["stale delete excerpt", "--color-text-subtle", [PAGE, ...LINE_TINTS.delete]],
	["rendered addition", "--color-text", [PAGE, "--color-md-word-add-bg"]],
	["rendered deletion", "--color-text", [PAGE, "--color-md-word-delete-bg"]],
	["Find match", "--color-on-accent", [SURFACE, "--color-accent"]],
	["inline code", "--color-text", [CARD, "--color-muted-bg"]],
];

function codeChecks(state: SelectionState): Check[] {
	const { fill, stands } = SELECTIONS[state];

	return LINES.flatMap(([line, under]) => [
		...SYNTAX.map((hue) =>
			aa(`${state} ${line} selection on ${hue}`, {
				ink: `--color-syn-${hue}`,
				on: [...under, fill],
			}),
		),
		aa(`${state} ${line} selection on plain text`, {
			ink: "--color-diff-text",
			on: [...under, fill],
		}),
		aa(`${state} ${line} selection on trailing whitespace`, {
			ink: "--color-trailing-ws-fg",
			on: [...under, fill, "--color-trailing-ws-bg"],
		}),
		apart(`${state} selection against ${line}`, {
			fill: under,
			beside: [...under, fill],
			target: stands,
		}),
	]);
}

function proseChecks(state: SelectionState): Check[] {
	const { fill, stands } = SELECTIONS[state];

	return [PAGE, SURFACE, RAISED].flatMap((surface) => [
		...["--color-text-strong", "--color-text", "--color-text-muted"].map(
			(ink) =>
				aa(`${state} prose selection on ${ink} in ${surface}`, {
					ink,
					on: [surface, fill],
				}),
		),
		apart(`${state} selection against ${surface}`, {
			fill: [surface],
			beside: [surface, fill],
			target: stands,
		}),
	]);
}

function passageChecks(state: SelectionState): Check[] {
	return PASSAGES.map(([passage, ink, under]) =>
		aa(`${state} selection on ${passage}`, {
			ink,
			on: [...under, SELECTIONS[state].fill],
		}),
	);
}

export const SELECTION: Section = {
	title: "Text selection, which keeps each token's own ink",
	checks: (["active", "inactive"] as const).flatMap((state) => [
		...codeChecks(state),
		...proseChecks(state),
		...passageChecks(state),
	]),
};
