import { type AST, parse } from "svelte/compiler";
import { descendants, isElement, lineOf, type Node } from "./markup-tree.js";
import { lineAt, withoutComments } from "./source-text.js";

/** Unicode's Geometric Shapes, Miscellaneous Symbols and Dingbats blocks, the
 *  triangles, circles, warning signs and check marks a component might type in
 *  place of an icon. */
const SYMBOL = /[\u25A0-\u27BF]/gu;

/** The symbols a component draws as text, in its markup, its script or its
 *  stylesheet, each with its line. A comment draws nothing. A symbol drawn as
 *  text takes the font's weight and size, where the app's icons are lucide's
 *  strokes at the sizes the design system names. */
export function typedSymbols(source: string): string[] {
	const blanked = withoutComments(source);

	return Array.from(blanked.matchAll(SYMBOL)).map((match) => {
		const line = lineAt(blanked, match.index);
		return `"${match[0]}" at line ${line}`;
	});
}

/** The icon scale: 12 inside small or callout text, a chip and a pill, 14 on
 *  a control or a row, 16 standing alone. */
const ICON_SIZES = new Set([12, 14, 16]);

/** Components that take a numeric `size` and draw no glyph. */
const NOT_GLYPHS = new Set(["Avatar"]);

function numberIn(value: AST.Attribute["value"]): number | null {
	const tag = Array.isArray(value) ? value[0] : value;
	if (typeof tag !== "object" || tag.type !== "ExpressionTag") return null;
	const { expression } = tag;
	return expression.type === "Literal" && typeof expression.value === "number"
		? expression.value
		: null;
}

/** Every glyph a component draws at a size off the icon scale, or with a
 *  stroke of its own, each with its line. Lucide draws every icon at one
 *  stroke, so one set of sizes keeps rows that should match matching. */
export function offScaleGlyphs(source: string): string[] {
	const ast = parse(source, { modern: true });

	return descendants(ast.fragment, "Component")
		.filter(isElement)
		.filter((element) => !NOT_GLYPHS.has(element.name))
		.flatMap((element) => {
			const at = `at line ${lineOf(source, element)}`;
			return element.attributes
				.flatMap(offScaleMarks)
				.map((mark) => `<${element.name} ${mark}> ${at}`);
		});
}

function offScaleMarks(
	attribute: AST.ElementLike["attributes"][number],
): string[] {
	if (attribute.type !== "Attribute") return [];
	if (attribute.name === "strokeWidth") return ["strokeWidth"];
	if (attribute.name !== "size") return [];

	const size = numberIn(attribute.value);
	return size === null || ICON_SIZES.has(size) ? [] : [`size={${size}}`];
}

const FOLD_GLYPHS = new Set([
	"@lucide/svelte/icons/chevron-down",
	"@lucide/svelte/icons/chevron-right",
]);

/** The names a component imports lucide's fold chevrons under. */
function foldGlyphNames(ast: AST.Root): Map<string, string> {
	const names = new Map<string, string>();
	for (const script of [ast.module, ast.instance]) {
		for (const statement of script?.content.body ?? []) {
			if (statement.type !== "ImportDeclaration") continue;
			const from = String(statement.source.value);
			if (!FOLD_GLYPHS.has(from)) continue;
			for (const specifier of statement.specifiers) {
				names.set(specifier.local.name, from);
			}
		}
	}
	return names;
}

/** Every `{#if}` that swaps lucide's down and right chevrons, each with its
 *  line. A fold leads with `FoldChevron`, so every fold turns the same way at
 *  the same size. */
export function handDrawnFolds(source: string): string[] {
	const ast = parse(source, { modern: true });
	const names = foldGlyphNames(ast);
	const glyphsIn = (fragment: AST.Fragment | null) =>
		new Set(
			(fragment?.nodes ?? []).flatMap((node) =>
				node.type === "Component" && names.has(node.name)
					? [names.get(node.name)]
					: [],
			),
		);

	return descendants(ast.fragment, "IfBlock")
		.map((node) => node as Node & AST.IfBlock)
		.filter((block) => {
			const drawn = glyphsIn(block.consequent);
			const otherwise = glyphsIn(block.alternate);
			return Array.from(drawn).some(
				(glyph) => otherwise.size > 0 && !otherwise.has(glyph),
			);
		})
		.map((block) => `{#if} at line ${lineOf(source, block)}`);
}
