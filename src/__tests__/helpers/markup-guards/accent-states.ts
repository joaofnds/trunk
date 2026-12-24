import { parse } from "svelte/compiler";
import { scope, words } from "./class-strings.js";
import { DECLARATION, RULE } from "./css-rules.js";
import { elementsIn, lineOf } from "./markup-tree.js";
import { lineAt, withoutComments } from "./source-text.js";

/** A variant that paints a hover or a selection: the pointer over it, the
 *  list's selection, a pressed toggle, the current entry, a highlighted item. */
const STATE_VARIANT =
	/^(?:(?:group|peer)-)?(?:hover|aria-selected|aria-pressed|aria-current|data-highlighted|data-selected)$/;
/** A utility that paints in the accent or its kin. */
const ACCENT_UTILITY =
	/^(?:bg|text|border(?:-[lrtbxyse])?|ring|outline|divide|fill|stroke|decoration|shadow)-(?:[\w-]*-)?(?:on-)?accent(?:-[\w-]+)?$/;

/** Every class a component's markup writes that paints a hover or a
 *  selection in the accent, each with its element and line. */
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

/** A selector for a hover or a selection: the pointer, an ARIA state, or a
 *  class named for the selection, the cursor or the current entry. */
const STATE_SELECTOR =
	/:hover|\[aria-(?:selected|pressed|current)|\[data-(?:highlighted|selected)|\.(?:[\w-]*-)?(?:selected|selection|cursor|current|highlighted|pressed)(?![\w])/;
const ACCENT_VAR = /var\(--(?:color-)?(?:[\w-]*-)?(?:on-)?accent(?:-[\w-]*)?\)/;
const STYLE_BLOCK = /<style[^>]*>([\s\S]*?)<\/style>/g;

/** Every declaration a stylesheet, or a component's `<style>`, paints a hover
 *  or a selection with in the accent, each with its selector and line. An
 *  outline is the focus ring's, which keeps the accent. */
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
