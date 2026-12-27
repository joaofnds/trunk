import { aa, aaa, apart, type Check, type Stack } from "../audit.js";
import { Stylesheet } from "../stylesheet.js";
import { SYNTAX } from "./inks.js";
import { SELECTIONS } from "./selections.js";

const WORD = ":is(.word-add, .word-delete, .merge-word)";
const syntax = Stylesheet.read("src/lib/diff/syntax-colors.css");

const INKS = [
	...SYNTAX.map((hue) => [
		hue,
		syntax.rule(WORD).valueOf(`--color-syn-${hue}`),
	]),
	["plain text", "--color-diff-text"],
	["whitespace", syntax.rule(WORD).valueOf("--color-invisible")],
	["trailing whitespace", syntax.rule(WORD).valueOf("--color-trailing-ws-fg")],
] as const;

const FILLS = {
	active: syntax.rule(WORD).valueOf("--color-selection"),
	inactive: syntax.rule(WORD).valueOf("--color-selection-inactive"),
};

export function wordChecks(name: string, line: Stack, word: string): Check[] {
	const patch: Stack = [...line, word];
	const selected = (state: keyof typeof FILLS): Stack => [
		...line,
		SELECTIONS[state].fill,
		word,
		FILLS[state],
	];

	return [
		apart(`${name} word stands apart from its line`, {
			fill: line,
			beside: patch,
			target: 2,
		}),
		...INKS.map(([role, ink]) =>
			aaa(`${name} ${role} on word`, { ink, on: patch }),
		),
		...(["active", "inactive"] as const).flatMap((state) => [
			apart(`${state} selection against ${name} word`, {
				fill: patch,
				beside: selected(state),
				target: SELECTIONS[state].stands,
			}),
			...INKS.map(([role, ink]) =>
				aa(`${name} ${role} on word in ${state} selection`, {
					ink,
					on: selected(state),
				}),
			),
		]),
	];
}
