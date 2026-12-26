import { type AST, parse } from "svelte/compiler";
import { theme } from "./theme-utilities.js";

const DECLARATION = /^\s+([\w-]+): (.+);$/gm;
const LAYERS_OF_ONE_PANE = Array.from(
	{ length: 9 },
	(_, step) => `z-${step + 1}`,
);

const said = new Map<string, Set<string>>();
for (const css of theme.candidatesToCss([
	...theme.getClassList().map(([name]) => name),
	...LAYERS_OF_ONE_PANE,
])) {
	const [rule = ""] = (css ?? "").split("\n}");
	for (const [, property, value] of rule.matchAll(DECLARATION)) {
		const values = said.get(property) ?? new Set();
		said.set(property, values.add(value));
	}
}

const SIDES = ["top", "right", "bottom", "left"] as const;
const BORDER = /^(\d+px) (solid|dashed) (.+)$/;
const SPELLINGS: Record<string, string> = {
	"align-items: start": "flex-start",
	"align-items: end": "flex-end",
	"align-self: start": "flex-start",
	"align-self: end": "flex-end",
	"flex: 1 1 0": "1",
	"flex: 1 1 auto": "auto",
	"flex: 0 0 auto": "none",
	"opacity: 0": "0%",
	"opacity: 1": "100%",
};

const has = (property: string, value: string): boolean =>
	said.get(property)?.has(value) ||
	(value === "0" && said.get(property)?.has("var(--space-0)")) ||
	false;

const parts = (value: string): string[] =>
	value.match(/(?:[^\s()]|\([^()]*(?:\([^()]*\)[^()]*)*\))+/g) ?? [];

/** A one-side `border-*` takes its color from `border-color`, which a utility
 *  sets for the four at once. */
function utilitySays(property: string, value: string): boolean {
	if (property === "padding" || property === "margin") {
		const [top, right = top, bottom = top, left = right] = parts(value);
		const sides = [top, right, bottom, left];
		return SIDES.every((side, at) => has(`${property}-${side}`, sides[at]));
	}

	const border = /^border(?:-(?:top|right|bottom|left))?$/.test(property)
		? BORDER.exec(value)
		: null;
	if (border) {
		const [, width, , color] = border;
		return has(`${property}-width`, width) && has("border-color", color);
	}

	if (property === "background") return has("background-color", value);

	if (property === "box-shadow") return has("--tw-shadow", value);

	return has(property, SPELLINGS[`${property}: ${value}`] ?? value);
}

const LEADING_OF_A_STEP = /^var\(--text-\w+--line-height\)$/;

/** A text step's utility sets the size and that step's line height together. */
function stepSays(
	{ property, value }: AST.CSS.Declaration,
	rule: AST.CSS.Rule,
): boolean {
	return (
		property === "line-height" &&
		LEADING_OF_A_STEP.test(value) &&
		rule.block.children.some(
			(child) =>
				child.type === "Declaration" &&
				child.property === "font-size" &&
				value === child.value.replace(/\)$/, "--line-height)"),
		)
	);
}

const isClass = (selector: AST.CSS.ComplexSelector): boolean =>
	selector.children.length === 1 &&
	selector.children[0].selectors.length === 1 &&
	selector.children[0].selectors[0].type === "ClassSelector";

/** The rules on a class alone that a utility says whole. Any structure in the
 *  selector, or one declaration the theme has no word for, keeps the rule. */
export function utilityRules(source: string): string[] {
	const rules = parse(source, { modern: true }).css?.children ?? [];

	return rules
		.filter((rule) => rule.type === "Rule")
		.filter((rule) => rule.prelude.children.every(isClass))
		.filter((rule) =>
			rule.block.children.every(
				(child) =>
					child.type === "Declaration" &&
					(utilitySays(child.property, child.value.replace(/\s+/g, " ")) ||
						stepSays(child, rule)),
			),
		)
		.map((rule) => source.slice(rule.prelude.start, rule.prelude.end));
}
