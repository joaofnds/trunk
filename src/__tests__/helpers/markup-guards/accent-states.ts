import { parse } from "svelte/compiler";
import { scope, words } from "./class-strings.js";
import { DECLARATION, RULE } from "./css-rules.js";
import { elementsIn, lineOf } from "./markup-tree.js";
import { lineAt, withoutComments } from "./source-text.js";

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
const STYLE_BLOCK = /<style[^>]*>([\s\S]*?)<\/style>/g;

export function accentStateRules(text: string): string[] {
	const styles = text.includes("<style")
		? text.replace(/[^\n]/g, " ").split("")
		: null;
	if (styles !== null) {
		for (const block of text.matchAll(STYLE_BLOCK)) {
			const start = (block.index ?? 0) + block[0].indexOf(block[1]);
			for (let i = 0; i < block[1].length; i++) styles[start + i] = block[1][i];
		}
	}
	const css = withoutComments(styles?.join("") ?? text);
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
