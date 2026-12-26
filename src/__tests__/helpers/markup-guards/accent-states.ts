import { parse } from "svelte/compiler";
import { lineAt } from "../../../../scripts/source-text.js";
import { scope, words } from "./class-strings.js";
import { DECLARATION, RULE } from "./css-rules.js";
import { elementsIn, lineOf } from "./markup-tree.js";

const STATE_VARIANT =
	/^(?:(?:group|peer)-)?(?:hover|aria-selected|aria-pressed|aria-current|data-highlighted|data-selected)$/;
const ACCENT_UTILITY =
	/^(?:bg|text|border(?:-[lrtbxyse])?|ring|outline|divide|fill|stroke|decoration|shadow)-(?:[\w-]*-)?(?:on-)?accent(?:-[\w-]+)?$/;

export function accentStateClasses(source: string): string[] {
	const ast = parse(source, { modern: true });
	const bindings = scope(ast.module, ast.instance);
	const elements = elementsIn(ast.fragment);

	return elements.flatMap((element) =>
		element.attributes
			.filter((attribute) => attribute.type === "Attribute")
			.filter((attribute) => attribute.name === "class")
			.flatMap((attribute) => words(attribute.value, bindings))
			.filter((word) => {
				const variants = word.split(":");
				const utility = variants.pop() ?? "";
				return (
					ACCENT_UTILITY.test(utility) &&
					variants.some((variant) => STATE_VARIANT.test(variant))
				);
			})
			.map(
				(word) =>
					`<${element.name}> ${word} at line ${lineOf(source, element)}`,
			),
	);
}

const STATE_SELECTOR =
	/:hover|\[aria-(?:selected|pressed|current)|\[data-(?:highlighted|selected)|\.(?:[\w-]*-)?(?:selected|selection|cursor|current|highlighted|pressed)(?![\w])/;
const ACCENT_VAR = /var\(--(?:color-)?(?:[\w-]*-)?(?:on-)?accent(?:-[\w-]*)?\)/;

export function accentStateRules(css: string): string[] {
	const at = (index: number) => lineAt(css, index);

	return Array.from(css.matchAll(RULE)).flatMap((rule) => {
		const selector = rule[1].replace(/\s+/g, " ").trim();
		if (!STATE_SELECTOR.test(selector)) return [];

		const body = (rule.index ?? 0) + rule[0].indexOf("{") + 1;
		return Array.from(rule[2].matchAll(DECLARATION))
			.filter(
				([, property, value]) =>
					!property.startsWith("outline") && ACCENT_VAR.test(value),
			)
			.map(
				(declaration) =>
					`${selector} ${declaration[2].match(ACCENT_VAR)?.[0]} at line ${at(body + (declaration.index ?? 0))}`,
			);
	});
}
