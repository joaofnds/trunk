import { DECLARATION, RULE } from "./css-rules.js";

const SCROLLS = /^(?:auto|scroll)$/;
const CLASS_NAME = /\.(-?[a-zA-Z_][\w-]*)/g;
const LAST_COMPOUND = /[^\s>+~]+$/;

interface Rule {
	readonly selector: string;
	readonly scrolls: boolean;
	readonly positions: boolean;
}

/** The rules that make a scroller of a box no rule positions. What is placed
 *  absolutely in one measures from a box further out, and makes that box taller
 *  than it shows. */
export function looseScrollers(css: string): string[] {
	const rules = Array.from(css.matchAll(RULE), ([, selectors, body]) =>
		readRules(selectors, body),
	).flat();
	const positioned = new Set(
		rules
			.filter((rule) => rule.positions)
			.flatMap((rule) => classesOf(rule.selector)),
	);

	return rules
		.filter((rule) => rule.scrolls && !rule.positions)
		.map((rule) => rule.selector)
		.filter((selector) =>
			classesOf(selector).every((name) => !positioned.has(name)),
		);
}

function readRules(selectors: string, body: string): Rule[] {
	const declared = Array.from(
		body.matchAll(DECLARATION),
		([, property, value]) => ({ property, value: value.trim() }),
	);
	const scrolls = declared.some(
		({ property, value }) =>
			/^overflow(?:-[xy])?$/.test(property) &&
			value.split(/\s+/).some((word) => SCROLLS.test(word)),
	);
	const positions = declared.some(
		({ property, value }) => property === "position" && value !== "static",
	);

	return selectors
		.split(",")
		.map((selector) => ({ selector: selector.trim(), scrolls, positions }));
}

function classesOf(selector: string): string[] {
	const last = LAST_COMPOUND.exec(selector)?.[0] ?? "";

	return Array.from(last.matchAll(CLASS_NAME), ([, name]) => name);
}
