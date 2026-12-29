import { type AST, parse } from "svelte/compiler";
import { lineAt, withoutComments } from "../../../../scripts/source-text.js";
import {
	defaultImportsIn,
	descendants,
	isElement,
	lineOf,
	type Node,
} from "./markup-tree.js";

/** Unicode's Geometric Shapes, Miscellaneous Symbols and Dingbats blocks, the
 *  triangles, circles, warning signs and check marks a component might type in
 *  place of an icon. */
const SYMBOL = /[\u25A0-\u27BF]/gu;

export function typedSymbols(source: string): string[] {
	const blanked = withoutComments(source);

	return Array.from(blanked.matchAll(SYMBOL)).map((match) => {
		const line = lineAt(blanked, match.index);
		return `"${match[0]}" at line ${line}`;
	});
}

const ICON_SIZES = new Set([12, 14, 16]);

const NOT_GLYPHS = new Set(["Avatar"]);

function numberIn(value: AST.Attribute["value"]): number | null {
	const tag = Array.isArray(value) ? value[0] : value;
	if (typeof tag !== "object" || tag.type !== "ExpressionTag") return null;

	const { expression } = tag;

	return expression.type === "Literal" && typeof expression.value === "number"
		? expression.value
		: null;
}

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

/** The primitives that size the glyph they hold, with a context lucide reads. */
const GLYPH_OWNERS = new Set([
	"Banner",
	"Button",
	"RowAction",
	"GutterGrip",
	"Chip",
	"StatusPill",
]);

interface OwnedGlyph {
	readonly element: AST.ElementLike;
	readonly owner: string;
}

function ownedComponents(source: string): OwnedGlyph[] {
	const ast = parse(source, { modern: true });

	return componentsIn(ast)
		.filter(({ name }) => GLYPH_OWNERS.has(name))
		.flatMap((owner) =>
			descendants(owner.fragment, "Component")
				.filter(isElement)
				.map((element) => ({ element, owner: owner.name })),
		);
}

export function sizedInsideTheirOwner(source: string): string[] {
	return ownedComponents(source)
		.filter(({ element }) => !NOT_GLYPHS.has(element.name))
		.filter(({ element }) => hasSizeInPixels(element))
		.map(
			({ element, owner }) =>
				`<${element.name} size> inside <${owner}> at line ${lineOf(source, element)}`,
		);
}

/** `size="sm"` names a step of a control, never a glyph's pixels. */
function hasSizeInPixels(element: AST.ElementLike): boolean {
	return element.attributes.some(
		(attribute) =>
			attribute.type === "Attribute" &&
			attribute.name === "size" &&
			attribute.value !== true &&
			!isText(attribute.value),
	);
}

function isText(value: Exclude<AST.Attribute["value"], true>): boolean {
	return Array.isArray(value) && value.every(({ type }) => type === "Text");
}

export function unsizedGlyphs(source: string): string[] {
	const ast = parse(source, { modern: true });
	const glyphs = new Set(
		defaultImportsIn(ast)
			.filter(([, from]) => from.startsWith("@lucide/svelte/icons/"))
			.map(([name]) => name),
	);
	const owned = new Set(
		ownedComponents(source).map(({ element }) => element.start),
	);

	return componentsIn(ast)
		.filter(({ name }) => glyphs.has(name))
		.filter(({ start }) => !owned.has(start))
		.filter((element) => !hasSizeInPixels(element))
		.map((element) => `<${element.name}> at line ${lineOf(source, element)}`);
}

const componentsIn = (ast: AST.Root) =>
	descendants(ast.fragment, "Component").filter(isElement);

const FOLD_GLYPHS = new Set([
	"@lucide/svelte/icons/chevron-down",
	"@lucide/svelte/icons/chevron-right",
]);

function foldGlyphNames(ast: AST.Root): Map<string, string> {
	return new Map(
		defaultImportsIn(ast).filter(([, from]) => FOLD_GLYPHS.has(from)),
	);
}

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
