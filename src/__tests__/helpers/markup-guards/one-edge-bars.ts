import { parse } from "svelte/compiler";
import { scope, words } from "./class-strings.js";
import { elementsIn, lineOf } from "./markup-tree.js";
import { lineAt, withoutComments } from "./source-text.js";

/** A color that marks a state: the accent and its kin, the status hues, a
 *  diff's add and delete, a graph lane. */
const STATE_HUE =
	/var\(--(?:[\w-]*-)?(?:accent|warning|warn|danger|err|success|ok|info|diff-add|diff-delete|lane)(?:-[\w-]*)?\)/;
const OFFSET = String.raw`-?[\d.]+(?:px)?`;
/** One inset shadow layer: its two offsets, any blur and spread, and its
 *  color, a `var()` or a Svelte expression that picks one. */
const INSET_LAYER = new RegExp(
	String.raw`inset\s+(${OFFSET})\s+(${OFFSET})((?:\s+${OFFSET})*)\s+(\{[^}]*\}|var\([^)]*\))`,
	"g",
);
const SIDE_BORDER =
	/border-(?:left|right|top|bottom|inline-start|inline-end|block-start|block-end)(?:-color)?\s*:\s*([^;}]*)/g;
const SIDE_WIDTH = /^border-[lrtbse](?:-\d+)?$/;
const STATE_BORDER =
	/^border(?:-[lrtbsexy])?-(?:accent|warning|danger|success|info|diff-add|diff-delete|lane)(?:-[\w-]+)?$/;

const isZero = (offset: string) => Number.parseFloat(offset) === 0;

/** The edge an inset layer offset on one axis draws along. */
function edgeOf([, x, y]: RegExpMatchArray): string {
	if (!isZero(x)) return Number.parseFloat(x) > 0 ? "left" : "right";
	return Number.parseFloat(y) > 0 ? "top" : "bottom";
}

const OPPOSITE: Record<string, string> = {
	left: "right",
	right: "left",
	top: "bottom",
	bottom: "top",
};

/** Whether `bar` is one layer of a shadow whose layers, listed together,
 *  draw two opposite edges of the box, which frames it rather than barring
 *  one edge, as a comment's range frames its lines. */
function framed(
	bar: RegExpMatchArray,
	bars: readonly RegExpMatchArray[],
	text: string,
): boolean {
	const listed = (from: RegExpMatchArray, to: RegExpMatchArray) =>
		/^\s*,\s*$/.test(text.slice((from.index ?? 0) + from[0].length, to.index));
	const at = bars.indexOf(bar);
	let first = at;
	while (first > 0 && listed(bars[first - 1], bars[first])) first -= 1;
	let last = at;
	while (last < bars.length - 1 && listed(bars[last], bars[last + 1])) {
		last += 1;
	}

	const edges = new Set(bars.slice(first, last + 1).map(edgeOf));
	return Array.from(edges).some((edge) => edges.has(OPPOSITE[edge]));
}

/** Every rule or shadow in a stylesheet or a component's text that marks a
 *  state with a bar along one edge, each with its line: an inset shadow
 *  offset on one axis in a state color, or one side's border in one. */
export function oneEdgeRules(text: string): string[] {
	const blanked = withoutComments(text);
	const at = (index: number) => lineAt(blanked, index);

	const bars = Array.from(blanked.matchAll(INSET_LAYER)).filter(
		([, x, y, spread, color]) =>
			[x, y].filter((offset) => !isZero(offset)).length === 1 &&
			spread.trim().split(/\s+/).filter(Boolean).every(isZero) &&
			STATE_HUE.test(color),
	);
	const shadows = bars
		.filter((bar) => !framed(bar, bars, blanked))
		.map(
			(match) =>
				`inset ${match[1]} ${match[2]} ${match[4].replace(/\s+/g, " ")} at line ${at(match.index)}`,
		);
	const borders = Array.from(blanked.matchAll(SIDE_BORDER))
		.filter(([, value]) => STATE_HUE.test(value))
		.map(
			(match) =>
				`${match[0].split(":")[0]} ${match[1].match(STATE_HUE)?.[0]} at line ${at(match.index)}`,
		);

	return [...shadows, ...borders];
}

/** Every element a component's markup draws with one side's border in a state
 *  color, from the words its class attributes and class directives can
 *  render, each with its line. */
export function oneEdgeClasses(source: string): string[] {
	const ast = parse(source, { modern: true });
	const bindings = scope(ast.module, ast.instance);
	const elements = elementsIn(ast.fragment);

	return elements.flatMap((element) => {
		const drawn = element.attributes.flatMap((attribute) => {
			if (attribute.type === "ClassDirective") return [attribute.name];
			if (attribute.type === "Attribute" && attribute.name === "class") {
				return words(attribute.value, bindings);
			}
			return [];
		});
		const bare = drawn.map((word) => word.slice(word.lastIndexOf(":") + 1));
		const side = bare.find((word) => SIDE_WIDTH.test(word));
		const hue = bare.find((word) => STATE_BORDER.test(word));
		return side && hue
			? [`<${element.name}> ${side} ${hue} at line ${lineOf(source, element)}`]
			: [];
	});
}
