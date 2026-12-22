import { readdirSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, relative, resolve } from "node:path";
import { type AST, parse, parseCss } from "svelte/compiler";
import { __unstable__loadDesignSystem } from "tailwindcss";
import { describe, expect, it } from "vitest";

const root = resolve(process.cwd(), "src");
const require = createRequire(import.meta.url);

function files(dir: string, extension: string): string[] {
	return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
		const full = join(dir, entry.name);
		if (entry.isDirectory()) return files(full, extension);
		return entry.name.endsWith(extension) ? [full] : [];
	});
}

const stripped = (file: string) =>
	readFileSync(file, "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

/** The design system the app builds: Tailwind over theme.css and nothing else,
 *  so a class the reset removed generates no CSS here either. */
const theme = await __unstable__loadDesignSystem(
	`@import "tailwindcss";\n${stripped(join(root, "theme.css"))}`,
	{
		base: root,
		loadStylesheet: async (id, base) => ({
			path: id,
			base,
			content: readFileSync(
				require.resolve(id === "tailwindcss" ? "tailwindcss/index.css" : id),
				"utf8",
			),
		}),
	},
);
const generated = new Map<string, boolean>();
function utility(word: string): boolean {
	const known = generated.get(word);
	if (known !== undefined) return known;

	const result = theme.candidatesToCss([word])[0] !== null;
	generated.set(word, result);
	return result;
}

/** Tailwind's variant anchors. `group` emits nothing itself; `group-hover:` reads it.
 *  A named one, `group/head`, is read only by `group-hover/head:`, so a group
 *  nested in another answers to its own pointer. */
const MARKERS = new Set(["group", "peer"]);
const NAMED_MARKER = /^(?:group|peer)\/[a-z][a-z-]*$/;

/** A class a script or test reaches for by selector is a hook, styled or not. */
const SELECTOR = /["'`](?:[^"'`]*[\s>,(+~])?\.(-?[a-zA-Z_][\w-]*)/g;
const selected = (source: string) =>
	[...source.matchAll(SELECTOR)].map(([, name]) => name);

const hooks = new Set(
	[
		...files(root, ".ts"),
		...files(resolve(process.cwd(), "tests"), ".ts"),
	].flatMap((file) => selected(readFileSync(file, "utf8"))),
);
const globalClasses = new Set(
	files(root, ".css").flatMap((file) =>
		[...stripped(file).matchAll(/\.(-?[a-zA-Z_][\w-]*)/g)].map(
			([, name]) => name,
		),
	),
);

type Node = Record<string, unknown>;
const isNode = (value: unknown): value is Node =>
	typeof value === "object" && value !== null && "type" in value;

function descendants(tree: unknown, type: string, found: Node[] = []): Node[] {
	if (Array.isArray(tree)) {
		for (const child of tree) descendants(child, type, found);
		return found;
	}
	if (!isNode(tree)) return found;

	if (tree.type === type) found.push(tree);
	for (const value of Object.values(tree)) descendants(value, type, found);
	return found;
}

const isClassSelector = (node: Node): node is Node & AST.CSS.ClassSelector =>
	node.type === "ClassSelector";
const ELEMENTS = ["RegularElement", "Component", "SvelteElement"];
const isElement = (node: Node): node is Node & AST.ElementLike =>
	ELEMENTS.includes(String(node.type));

type Expression = AST.ExpressionTag["expression"];
type Statement = AST.Script["content"]["body"][number];
/** The component's own `const` bindings, so a class string a primitive keeps
 *  in its script is read where the markup spreads it. */
type Scope = Map<string, Expression>;
const OPAQUE = "\u0000";
const PATTERNS = new Set([
	"ObjectPattern",
	"ArrayPattern",
	"RestElement",
	"AssignmentPattern",
]);
const isExpression = (node: { type: string }): node is Expression =>
	!PATTERNS.has(node.type);

function scope(...scripts: (AST.Script | null)[]): Scope {
	const bindings: Scope = new Map();
	const statements: Statement[] = scripts.flatMap(
		(script) => script?.content.body ?? [],
	);
	for (const statement of statements) {
		const declaration =
			statement.type === "ExportNamedDeclaration"
				? statement.declaration
				: statement;
		if (declaration?.type !== "VariableDeclaration") continue;
		if (declaration.kind !== "const") continue;
		for (const { id, init } of declaration.declarations) {
			if (id.type === "Identifier" && init) bindings.set(id.name, init);
		}
	}
	return bindings;
}

/** Every string an attribute's expression can evaluate to, or null when the
 *  value is computed, a call or a binding the scope lacks, and the static text
 *  around it is all a reader can check. A lookup into a const object yields
 *  every value it holds, since which one the markup picks is a runtime matter. */
function literals(node: Expression, bindings: Scope): string[] | null {
	const of = (child: Expression) => literals(child, bindings) ?? [OPAQUE];
	switch (node.type) {
		case "Literal":
			return [typeof node.value === "string" ? node.value : ""];
		case "TemplateLiteral": {
			let acc = [""];
			node.quasis.forEach((quasi, i) => {
				acc = acc.map((a) => a + (quasi.value.cooked ?? ""));
				const expression = node.expressions[i];
				if (expression) acc = product(acc, of(expression));
			});
			return acc;
		}
		case "BinaryExpression":
			return node.operator === "+" && node.left.type !== "PrivateIdentifier"
				? product(of(node.left), of(node.right))
				: null;
		case "ConditionalExpression":
			return [...of(node.consequent), ...of(node.alternate)];
		case "LogicalExpression":
			return node.operator === "&&"
				? [...of(node.right), ""]
				: [...of(node.left), ...of(node.right)];
		case "ArrayExpression":
			return node.elements.flatMap((element) =>
				element && element.type !== "SpreadElement" ? of(element) : [OPAQUE],
			);
		case "ObjectExpression":
			return node.properties.map((property) => {
				if (property.type !== "Property" || property.computed) return OPAQUE;
				const key = property.key;
				if (key.type === "Identifier") return key.name;
				return key.type === "Literal" ? String(key.value) : OPAQUE;
			});
		case "Identifier": {
			if (node.name === "undefined") return [""];

			const bound = bindings.get(node.name);
			return bound ? literals(bound, bindings) : null;
		}
		case "MemberExpression": {
			if (node.object.type !== "Identifier") return null;
			const bound = bindings.get(node.object.name);
			if (bound?.type !== "ObjectExpression") return null;
			return bound.properties.flatMap((property) =>
				property.type === "Property" && isExpression(property.value)
					? of(property.value)
					: [OPAQUE],
			);
		}
		default:
			return null;
	}
}

function product(prefixes: string[], options: string[]): string[] {
	const combined = prefixes.flatMap((p) => options.map((o) => p + o));
	if (combined.length > 512)
		throw new Error("class expression too wide to enumerate");
	return combined;
}

type Chunks = AST.Attribute["value"];
/** Every whole string an attribute can render. A string holding OPAQUE has a
 *  part the parser cannot see past. */
function texts(value: Chunks, bindings: Scope): string[] {
	if (value === true) return [""];
	let acc = [""];
	for (const chunk of Array.isArray(value) ? value : [value]) {
		const options =
			chunk.type === "Text"
				? [chunk.data]
				: (literals(chunk.expression, bindings) ?? [OPAQUE]);
		acc = product(acc, options);
	}
	return acc;
}

/** The words an attribute can render, a `class` or a `role`. A word holding
 *  OPAQUE has a part the parser cannot see past, and its static prefix is all
 *  that is known of it. */
function words(value: Chunks, bindings: Scope): string[] {
	return [
		...new Set(
			texts(value, bindings)
				.flatMap((s) => s.split(/\s+/))
				.filter(Boolean),
		),
	];
}

/** The line of the source an element starts on, as a guard's message names it. */
const lineOf = (source: string, element: { start: number }) =>
	source.slice(0, element.start).split("\n").length;

const isStatic = (value: AST.StyleDirective["value"]): value is AST.Text[] =>
	Array.isArray(value) && value.every((chunk) => chunk.type === "Text");

function component(file: string) {
	const source = readFileSync(file, "utf8");
	const ast = parse(source, { modern: true });
	const declared = new Set([...globalClasses, ...hooks, ...MARKERS]);
	for (const selector of descendants(ast.css, "ClassSelector")) {
		if (isClassSelector(selector)) declared.add(selector.name);
	}
	if (ast.instance) {
		for (const name of selected(
			source.slice(ast.instance.start, ast.instance.end),
		)) {
			declared.add(name);
		}
	}
	const attributes = descendants(ast.fragment, "RegularElement")
		.concat(
			descendants(ast.fragment, "Component"),
			descendants(ast.fragment, "SvelteElement"),
		)
		.filter(isElement)
		.flatMap((element) => element.attributes);
	return { declared, attributes, bindings: scope(ast.module, ast.instance) };
}

function classOffences(file: string): string[] {
	const { declared, attributes, bindings } = component(file);
	const vouched = (word: string) =>
		declared.has(word) || NAMED_MARKER.test(word) || utility(word);
	const offences = new Set<string>();
	for (const attribute of attributes) {
		if (attribute.type === "ClassDirective" && !vouched(attribute.name)) {
			offences.add(`class:${attribute.name}`);
		}
		if (attribute.type !== "Attribute" || attribute.name !== "class") continue;
		for (const word of words(attribute.value, bindings)) {
			const shown = word.replaceAll(OPAQUE, "{…}");
			if (/\[|\(--/.test(word)) {
				offences.add(`${shown} (an arbitrary value; declare a token)`);
			} else if (word.includes(OPAQUE)) {
				const prefix = word.slice(0, word.indexOf(OPAQUE));
				if (prefix && ![...declared].some((name) => name.startsWith(prefix))) {
					offences.add(`${shown} (no declared class starts with "${prefix}")`);
				}
			} else if (!vouched(word)) {
				offences.add(word);
			}
		}
	}
	return [...offences];
}

/** Every caret color a component sets other than the text color, in a class,
 *  a style directive or its own `<style>`, since a field inherits its caret
 *  color from any element around it. */
function caretColors(file: string): string[] {
	const source = readFileSync(file, "utf8");
	const ast = parse(source, { modern: true });
	const { attributes, bindings } = component(file);
	const found: string[] = [];
	for (const attribute of attributes) {
		if (
			attribute.type === "StyleDirective" &&
			attribute.name === "caret-color"
		) {
			found.push("style:caret-color");
		}
		if (attribute.type !== "Attribute" || attribute.name !== "class") continue;
		found.push(
			...words(attribute.value, bindings).filter(
				(word) =>
					/(?:^|:)caret-/.test(word) && !/(?:^|:)caret-text$/.test(word),
			),
		);
	}
	const styles = ast.css
		? source.slice(ast.css.content.start, ast.css.content.end)
		: "";
	for (const [, value] of styles.matchAll(/caret-color\s*:\s*([^;}]+)/g)) {
		if (value.trim() !== "var(--color-text)")
			found.push(`caret-color: ${value.trim()}`);
	}
	return found;
}

/** Every class a component writes that fades a disabled control. A control
 *  the state does not offer greys, as `Button`, `TextField` and `Switch` do,
 *  because a faded accent reads as another color rather than as unavailable. */
function disabledFades(file: string): string[] {
	const { attributes, bindings } = component(file);
	return attributes
		.filter((attribute) => attribute.type === "Attribute")
		.filter((attribute) => attribute.name === "class")
		.flatMap((attribute) => words(attribute.value, bindings))
		.filter((word) =>
			/(?:^|:)(?:[a-z-]*-)?disabled:(?:.*:)?opacity-/.test(word),
		);
}

function staticStyleDirectives(file: string): string[] {
	return component(file)
		.attributes.filter((attribute) => attribute.type === "StyleDirective")
		.filter(
			(directive) =>
				!directive.name.startsWith("--") && isStatic(directive.value),
		)
		.map((directive) => `style:${directive.name}`);
}

const components = files(root, ".svelte").map((file) => relative(root, file));

/** The primitives live here; everything else draws a control through one of them. */
const PRIMITIVES = "lib/ui/";

const CONTROL_ROLES = ["button", "tab"];
/** The one type an `<input>` may take outside the primitives, since it draws
 *  nothing. Every other type draws a field, a button, a box to check or a
 *  slider in the platform's own look, and a missing, empty or unknown type
 *  draws a text field. */
const UNGUARDED_TYPES = ["hidden"];
/** The elements that draw a control or a part of one in the platform's own
 *  look, each of which a primitive in `src/lib/ui` draws instead. */
const RAW_TAGS = [
	"button",
	"textarea",
	"summary",
	"progress",
	"details",
	"select",
];
const UNREAD = "{…}";

/** An `<input>` that draws a field or a button: any type but the unguarded
 *  ones, in any case, or a type the scope cannot enumerate. */
function inputMark(element: AST.ElementLike, bindings: Scope): string | null {
	const type = element.attributes.find(
		(a): a is AST.Attribute => a.type === "Attribute" && a.name === "type",
	);
	if (!type) return "<input>";

	const types = type.value === true ? [""] : words(type.value, bindings);
	if (types.some((t) => t.includes(OPAQUE))) return `<input type=${UNREAD}>`;
	if (types.length === 0) return '<input type="">';

	const drawn = types.find((t) => !UNGUARDED_TYPES.includes(t.toLowerCase()));
	return drawn === undefined ? null : `<input type="${drawn}">`;
}

/** What makes one element a control, as the tag would be written: a `role` or
 *  a `this` that can be a control's, or that the scope cannot enumerate. */
function controlMarks(element: AST.ElementLike, bindings: Scope): string[] {
	const marks: string[] = [];
	if (element.type === "RegularElement" && RAW_TAGS.includes(element.name)) {
		marks.push(`<${element.name}>`);
	}

	if (element.type === "RegularElement" && element.name === "input") {
		const mark = inputMark(element, bindings);
		if (mark) marks.push(mark);
	}

	if (element.type === "SvelteElement") {
		const tags = literals(element.tag, bindings) ?? [OPAQUE];
		if (tags.some((tag) => tag.includes(OPAQUE))) {
			marks.push(`<svelte:element this=${UNREAD}>`);
		}
		for (const tag of RAW_TAGS) {
			if (tags.includes(tag)) marks.push(`<svelte:element this="${tag}">`);
		}
		if (tags.includes("input") && inputMark(element, bindings)) {
			marks.push('<svelte:element this="input">');
		}
	}

	for (const attribute of element.attributes) {
		if (attribute.type !== "Attribute" || attribute.name !== "role") continue;
		for (const role of words(attribute.value, bindings)) {
			if (role.includes(OPAQUE)) {
				marks.push(`<${element.name} role=${UNREAD}>`);
			} else if (CONTROL_ROLES.includes(role)) {
				marks.push(`<${element.name} role="${role}">`);
			}
		}
	}

	return marks;
}

/** A control written where a primitive should be: one of the raw tags, an
 *  `<input>` of any type but the unguarded ones, an element a
 *  `role` turns into a button or a tab, or a `<svelte:element>` that can render
 *  one of those. A `role` or a `this` the scope cannot enumerate counts, since
 *  it can be either. The primitive carries the frame, the sizes and the focus
 *  ring, and a control in scoped CSS passes every other guard while looking
 *  right (docs/design-system.md, Primitives). */
function rawControls(source: string): string[] {
	const ast = parse(source, { modern: true });
	const bindings = scope(ast.module, ast.instance);
	const elements = descendants(ast.fragment, "RegularElement")
		.concat(descendants(ast.fragment, "SvelteElement"))
		.filter(isElement)
		.sort((a, b) => a.start - b.start);

	return elements.flatMap((element) => {
		const line = lineOf(source, element);

		return controlMarks(element, bindings).map(
			(mark) => `${mark} at line ${line}`,
		);
	});
}

/** Unicode's Geometric Shapes, Miscellaneous Symbols and Dingbats blocks, the
 *  triangles, circles, warning signs and check marks a component might type in
 *  place of an icon. */
const SYMBOL = /[\u25A0-\u27BF]/gu;
const COMMENT = /<!--[\s\S]*?-->|\/\*[\s\S]*?\*\/|(?<![:"'`\w])\/\/[^\n]*/g;

/** The symbols a component draws as text, in its markup, its script or its
 *  stylesheet, each with its line. A comment draws nothing. A symbol drawn as
 *  text takes the font's weight and size, where the app's icons are lucide's
 *  strokes at the sizes the design system names. */
function typedSymbols(source: string): string[] {
	const blanked = source.replace(COMMENT, (comment) =>
		comment.replace(/[^\n]/g, " "),
	);

	return [...blanked.matchAll(SYMBOL)].map((match) => {
		const line = blanked.slice(0, match.index).split("\n").length;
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
function offScaleGlyphs(source: string): string[] {
	const ast = parse(source, { modern: true });
	const found: string[] = [];
	for (const element of descendants(ast.fragment, "Component")) {
		if (!isElement(element) || NOT_GLYPHS.has(element.name)) continue;
		for (const attribute of element.attributes) {
			if (attribute.type !== "Attribute") continue;
			const at = `at line ${lineOf(source, element)}`;
			if (attribute.name === "strokeWidth") {
				found.push(`<${element.name} strokeWidth> ${at}`);
			}
			if (attribute.name !== "size") continue;
			const size = numberIn(attribute.value);
			if (size !== null && !ICON_SIZES.has(size)) {
				found.push(`<${element.name} size={${size}}> ${at}`);
			}
		}
	}
	return found;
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
function handDrawnFolds(source: string): string[] {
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
			return [...drawn].some(
				(glyph) => otherwise.size > 0 && !otherwise.has(glyph),
			);
		})
		.map((block) => `{#if} at line ${lineOf(source, block)}`);
}

/** A label that says its work is under way, as "Committing..." or "Pulling…". */
const UNDER_WAY = /\b[A-Z][a-z]*ing(?:\.\.\.|…)/;

/** Every `Button` whose label says its work is under way, each with its line.
 *  A button holds its running work with `busy`, which keeps its own label,
 *  color and focus and turns the spinner, where a swapped label is the sign of
 *  a button disabled while it works. */
function underWayLabels(source: string): string[] {
	const ast = parse(source, { modern: true });

	return descendants(ast.fragment, "Component")
		.map((node) => node as Node & AST.Component)
		.filter((button) => button.name === "Button")
		.filter((button) =>
			button.fragment.nodes.some((child) =>
				UNDER_WAY.test(source.slice(child.start, child.end)),
			),
		)
		.map((button) => `Button at line ${lineOf(source, button)}`);
}

/** The shadows that raise a surface over the app: the utilities and the
 *  tokens behind them. */
const RAISED_SHADOW =
	/(?<![\w-])shadow-(?:md|lg)(?![\w-])|var\(--shadow-(?:md|lg|1|2)\)/g;

/** Every raised shadow a component draws itself, each with its line. A menu
 *  or a panel that opens over the app takes its surface from `Popover`, so
 *  every one floats at the same height with the same frame. */
function raisedShadows(source: string): string[] {
	const blanked = source.replace(COMMENT, (comment) =>
		comment.replace(/[^\n]/g, " "),
	);

	return [...blanked.matchAll(RAISED_SHADOW)].map((match) => {
		const line = blanked.slice(0, match.index).split("\n").length;
		return `${match[0]} at line ${line}`;
	});
}

const KEYFRAMES = /@keyframes\s+([\w-]+)\s*\{((?:[^{}]|\{[^{}]*\})*)\}/g;
const TURNS = /\brotate\b/;

/** The keyframes a stylesheet declares that turn something. Work under way
 *  turns the app's one spinner, `animate-spin` from `src/app.css`, so a second
 *  spin is a second look for the same state. */
function spinningKeyframes(css: string): string[] {
	return [...css.matchAll(KEYFRAMES)]
		.filter(([, , body]) => TURNS.test(body))
		.map(([, name]) => name);
}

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
	bars: RegExpMatchArray[],
	text: string,
): boolean {
	const listed = (from: RegExpMatchArray, to: RegExpMatchArray) =>
		/^\s*,\s*$/.test(text.slice((from.index ?? 0) + from[0].length, to.index));
	const at = bars.indexOf(bar);
	let first = at;
	while (first > 0 && listed(bars[first - 1], bars[first])) first -= 1;
	let last = at;
	while (last < bars.length - 1 && listed(bars[last], bars[last + 1]))
		last += 1;

	const edges = new Set(bars.slice(first, last + 1).map(edgeOf));
	return [...edges].some((edge) => edges.has(OPPOSITE[edge]));
}

/** Every rule or shadow in a stylesheet or a component's text that marks a
 *  state with a bar along one edge, each with its line: an inset shadow
 *  offset on one axis in a state color, or one side's border in one. */
function oneEdgeRules(text: string): string[] {
	const blanked = text.replace(COMMENT, (comment) =>
		comment.replace(/[^\n]/g, " "),
	);
	const at = (index: number) => blanked.slice(0, index).split("\n").length;

	const bars = [...blanked.matchAll(INSET_LAYER)].filter(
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
	const borders = [...blanked.matchAll(SIDE_BORDER)]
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
function oneEdgeClasses(source: string): string[] {
	const ast = parse(source, { modern: true });
	const bindings = scope(ast.module, ast.instance);
	const elements = [
		...descendants(ast.fragment, "RegularElement"),
		...descendants(ast.fragment, "Component"),
		...descendants(ast.fragment, "SvelteElement"),
	].filter(isElement);

	return elements.flatMap((element) => {
		const drawn = element.attributes.flatMap((attribute) => {
			if (attribute.type === "ClassDirective") return [attribute.name];
			if (attribute.type === "Attribute" && attribute.name === "class")
				return words(attribute.value, bindings);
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

/** A variant that paints a hover or a selection: the pointer over it, the
 *  list's selection, a pressed toggle, the current entry, a highlighted item. */
const STATE_VARIANT =
	/^(?:(?:group|peer)-)?(?:hover|aria-selected|aria-pressed|aria-current|data-highlighted|data-selected)$/;
/** A utility that paints in the accent or its kin. */
const ACCENT_UTILITY =
	/^(?:bg|text|border(?:-[lrtbxyse])?|ring|outline|divide|fill|stroke|decoration|shadow)-(?:[\w-]*-)?(?:on-)?accent(?:-[\w-]+)?$/;

/** Every class a component's markup writes that paints a hover or a
 *  selection in the accent, each with its element and line. */
function accentStateClasses(source: string): string[] {
	const ast = parse(source, { modern: true });
	const bindings = scope(ast.module, ast.instance);
	const elements = [
		...descendants(ast.fragment, "RegularElement"),
		...descendants(ast.fragment, "Component"),
		...descendants(ast.fragment, "SvelteElement"),
	].filter(isElement);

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
function accentStateRules(text: string): string[] {
	const styles = text.includes("<style")
		? text.replace(/[^\n]/g, " ").split("")
		: null;
	if (styles !== null) {
		for (const block of text.matchAll(STYLE_BLOCK)) {
			const start = (block.index ?? 0) + block[0].indexOf(block[1]);
			for (let i = 0; i < block[1].length; i++) styles[start + i] = block[1][i];
		}
	}
	const css = (styles?.join("") ?? text).replace(COMMENT, (comment) =>
		comment.replace(/[^\n]/g, " "),
	);
	const at = (index: number) => css.slice(0, index).split("\n").length;

	return [...css.matchAll(RULE)].flatMap((rule) => {
		const selector = rule[1].replace(/\s+/g, " ").trim();
		if (!STATE_SELECTOR.test(selector)) return [];
		const body = (rule.index ?? 0) + rule[0].indexOf("{") + 1;
		return [...rule[2].matchAll(DECLARATION)]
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

/** What a primitive draws on its own element: its type, its colors, its fill,
 *  its frame and its ring. Placing, sizing and insetting the element stays
 *  with the caller. */
const LOOK = new Set([
	"color",
	"caret-color",
	"-webkit-text-fill-color",
	"accent-color",
	"font",
	"font-family",
	"font-size",
	"font-weight",
	"font-style",
	"line-height",
	"letter-spacing",
	"text-decoration",
	"text-transform",
	"background",
	"background-color",
	"box-shadow",
	"outline",
	"outline-color",
	"outline-style",
	"outline-width",
	"outline-offset",
	"border-color",
	"border-radius",
	"opacity",
]);
/** The elements only a primitive draws, since a raw one fails `rawControls`. */
const PRIMITIVE_ELEMENT =
	/(?:^|[\s>+~,(])(?:textarea|input|button|dialog)(?![\w-])/;
const GLOBAL = /:global\(((?:[^()]|\([^()]*\))*)\)/g;
/** A `:has()` picks the rule's subject and styles nothing inside it. */
const HAS = /:has\((?:[^()]|\([^()]*\))*\)/g;
/** A `:not()` names what the rule leaves alone. */
const NOT = /:not\((?:[^()]|\([^()]*\))*\)/g;
/** A part of the element the primitive draws whole. */
const DRAWN_PART = /::(?:placeholder|selection)/;

const isRule = (node: Node): node is Node & AST.CSS.Rule =>
	node.type === "Rule";

/** What `rule` sets of a primitive's look, when `reaches` finds a primitive's
 *  element in the element it styles. */
function restyles(
	source: string,
	rule: AST.CSS.Rule,
	reaches: (subject: string) => boolean,
): string[] {
	const selector = source
		.slice(rule.prelude.start, rule.prelude.end)
		.replace(/\s+/g, " ");
	const subject = selector.replace(HAS, "").replace(NOT, "");
	if (!reaches(subject)) return [];

	const line = source.slice(0, rule.start).split("\n").length;
	const whole = DRAWN_PART.test(subject);
	return rule.block.children
		.filter((child) => child.type === "Declaration")
		.filter((declaration) => whole || LOOK.has(declaration.property))
		.map(
			(declaration) =>
				`${selector} sets ${declaration.property} at line ${line}`,
		);
}

/** A `<style>` rule that sets how a primitive's own element looks, reached
 *  through `:global()`. The caller's rule is unlayered and beats the
 *  primitive's utilities, so the primitive's states stop showing: a busy field
 *  that keeps its strong text never greys (docs/design-system.md, Primitives). */
function restyledPrimitives(source: string): string[] {
	const ast = parse(source, { modern: true });
	if (!ast.css) return [];

	return descendants(ast.css, "Rule")
		.filter(isRule)
		.flatMap((rule) =>
			restyles(source, rule, (subject) =>
				[...subject.matchAll(GLOBAL)].some(([, inner]) =>
					PRIMITIVE_ELEMENT.test(inner),
				),
			),
		);
}

/** A global stylesheet's rule that sets how a primitive's element looks from
 *  outside a layer. Tailwind layers the primitive's utilities, and an unlayered
 *  rule beats every layered one, so a disabled field would keep its placeholder
 *  in the enabled color. Under `@layer base` the same rule is a default the
 *  utilities override. */
function unlayeredRestyles(css: string): string[] {
	const found: string[] = [];
	const visit = (
		nodes: (AST.CSS.Rule | AST.CSS.Atrule | AST.CSS.Declaration)[],
	) => {
		for (const node of nodes) {
			if (node.type === "Rule") {
				found.push(
					...restyles(css, node, (subject) => PRIMITIVE_ELEMENT.test(subject)),
				);
				visit(node.block.children);
			} else if (
				node.type === "Atrule" &&
				node.name !== "layer" &&
				node.block
			) {
				visit(node.block.children);
			}
		}
	};

	visit(parseCss(css).children);
	return found;
}

const STEP = /^text-(caption|small|callout|body|title|display)$/;
const LEADING = /^leading-/;

/** A `<textarea>` on a text step without a leading of its own. The step pairs
 *  the line height of a one-line label, and a field that wraps reads a
 *  unitless leading instead (docs/design-system.md, Tokens). */
function textareasOnLabelLeading(source: string): string[] {
	const ast = parse(source, { modern: true });
	const bindings = scope(ast.instance, ast.module);
	return descendants(ast.fragment, "RegularElement")
		.filter(isElement)
		.filter((element) => element.name === "textarea")
		.filter(
			(element) =>
				!element.attributes.some(
					(a) => a.type === "StyleDirective" && a.name === "line-height",
				),
		)
		.filter((element) => {
			const classes = element.attributes
				.filter(
					(a): a is AST.Attribute =>
						a.type === "Attribute" && a.name === "class",
				)
				.flatMap((a) => (a.value === true ? [] : words(a.value, bindings)));
			return (
				classes.some((w) => STEP.test(w)) &&
				!classes.some((w) => LEADING.test(w))
			);
		})
		.map((element) => `<textarea> at line ${lineOf(source, element)}`);
}

/** What makes WebKit paint an element through a layer of its own. Inside an
 *  svg `foreignObject` at a page zoom other than 1, that layer lands at its
 *  unzoomed size and place, off the element's box, and is never erased
 *  (TRUNK-421). Each entry was seen doing it in WKWebView except `mask`,
 *  `contain` other than `paint`, and `animation`, which are here for what they
 *  set. An overflow clip, a shadow, a `z-index` alone, an alpha colour, and
 *  opacity on the svg or on a `<g>` around the `foreignObject` paint in place.
 *  CSS opacity on the `foreignObject` itself hides what it holds. */
const LAYERING = new Set([
	"opacity",
	"transform",
	"translate",
	"scale",
	"rotate",
	"filter",
	"backdrop-filter",
	"will-change",
	"isolation",
	"mix-blend-mode",
	"clip-path",
	"mask",
	"mask-image",
	"contain",
	"perspective",
	"position",
	"animation",
]);
/** The values that leave the layer off. */
const INERT = new Set(["none", "auto", "normal", "static", "1", "100%"]);
const DECLARATION = /(?<![\w-])([a-z][a-z-]*)\s*:\s*([^;{}]+)/gi;

const layering = (property: string, value: string) =>
	LAYERING.has(property.toLowerCase()) &&
	!INERT.has(value.trim().toLowerCase());

const layers = (css: string) =>
	[...css.matchAll(DECLARATION)].some(([, property, value]) =>
		layering(property, value),
	);

const RULE = /([^{}]*)\{([^{}]*)\}/g;
const CLASS_NAME = /\.(-?[a-zA-Z_][\w-]*)/g;

/** The classes a selector names in a rule that gives a layer. */
function layeredClasses(css: string): Set<string> {
	const names = new Set<string>();
	for (const [, selector, body] of css.matchAll(RULE)) {
		if (!layers(body)) continue;
		for (const [, name] of selector.matchAll(CLASS_NAME)) names.add(name);
	}
	return names;
}

const globallyLayered = layeredClasses(
	files(root, ".css").map(stripped).join("\n"),
);

type Read = (file: string) => string;
const readSource: Read = (file) => readFileSync(file, "utf8");

/** What a component file knows about what it draws: the `const` bindings its
 *  class strings read, the classes its own `<style>` gives a layer, and the
 *  components it imports from this source tree. */
interface Drawing {
	file: string;
	source: string;
	ast: AST.Root;
	bindings: Scope;
	layered: Set<string>;
	imports: Map<string, string>;
}

function importedComponents(file: string, ast: AST.Root): Map<string, string> {
	const imports = new Map<string, string>();
	const statements = [ast.module, ast.instance].flatMap(
		(script) => script?.content.body ?? [],
	);
	for (const statement of statements) {
		if (statement.type !== "ImportDeclaration") continue;
		const from = String(statement.source.value);
		if (!from.endsWith(".svelte")) continue;
		const path = from.startsWith("$lib/")
			? join(root, "lib", from.slice("$lib/".length))
			: from.startsWith(".")
				? resolve(dirname(file), from)
				: null;
		if (!path) continue;
		for (const specifier of statement.specifiers) {
			if (specifier.type === "ImportDefaultSpecifier") {
				imports.set(specifier.local.name, path);
			}
		}
	}
	return imports;
}

function drawing(file: string, read: Read): Drawing {
	const source = read(file);
	const ast = parse(source, { modern: true });
	const styles = ast.css
		? source.slice(ast.css.content.start, ast.css.content.end)
		: "";
	return {
		file,
		source,
		ast,
		bindings: scope(ast.module, ast.instance),
		layered: layeredClasses(styles),
		imports: importedComponents(file, ast),
	};
}

const elementsIn = (fragment: AST.Fragment) =>
	ELEMENTS.flatMap((type) => descendants(fragment, type))
		.filter(isElement)
		.sort((a, b) => a.start - b.start);

/** What one attribute writes that can give its element a layer. A value the
 *  parser cannot read counts, since it can be anything. */
function layerMarks(
	attribute: AST.ElementLike["attributes"][number],
	at: Drawing,
): string[] {
	const layeredClass = (word: string) =>
		at.layered.has(word) ||
		globallyLayered.has(word) ||
		layers(theme.candidatesToCss([word])[0] ?? "");

	switch (attribute.type) {
		case "ClassDirective":
			return layeredClass(attribute.name) ? [`class:${attribute.name}`] : [];
		case "StyleDirective": {
			const value = isStatic(attribute.value)
				? attribute.value.map((chunk) => chunk.data).join("")
				: OPAQUE;
			return layering(attribute.name, value) ? [`style:${attribute.name}`] : [];
		}
		case "TransitionDirective": {
			const kind =
				attribute.intro && attribute.outro
					? "transition"
					: attribute.intro
						? "in"
						: "out";
			return [`${kind}:${attribute.name}`];
		}
		case "AnimateDirective":
			return [`animate:${attribute.name}`];
		case "Attribute":
			break;
		default:
			return [];
	}

	const written = texts(attribute.value, at.bindings);
	const unread = written.some((text) => text.includes(OPAQUE));
	if (attribute.name === "class") {
		if (unread) return [`class=${UNREAD}`];
		return words(attribute.value, at.bindings).filter(layeredClass);
	}
	if (attribute.name === "style") {
		if (unread) return [`style=${UNREAD}`];
		return written.some(layers) ? ["style"] : [];
	}
	if (!LAYERING.has(attribute.name.toLowerCase())) return [];
	return unread || written.some((text) => layering(attribute.name, text))
		? [`${attribute.name}=`]
		: [];
}

/** Every mark on the given elements, and in every component among them, read
 *  whole, since all a component draws lands where it is placed. */
function layeredElements(
	elements: AST.ElementLike[],
	at: Drawing,
	read: Read,
	seen: Set<string>,
): string[] {
	return elements.flatMap((element) => {
		const line = lineOf(at.source, element);
		const where = `<${element.name}> at ${relative(root, at.file)}:${line}`;
		const marks = element.attributes
			.flatMap((attribute) => layerMarks(attribute, at))
			.map((mark) => `${mark} on ${where}`);
		if (element.type !== "Component") return marks;

		const file = at.imports.get(element.name);
		if (!file)
			return [...marks, `${where}, a component this guard cannot read`];
		if (seen.has(file)) return marks;
		seen.add(file);
		const inner = drawing(file, read);
		return [
			...marks,
			...layeredElements(elementsIn(inner.ast.fragment), inner, read, seen),
		];
	});
}

/** Everything inside an svg `foreignObject`, the frame included, that WebKit
 *  can paint in a layer of its own. */
function layeredInForeignObjects(
	file: string,
	read: Read = readSource,
): string[] {
	const at = drawing(file, read);
	const frames = elementsIn(at.ast.fragment).filter(
		(element) => element.name === "foreignObject",
	);
	const seen = new Set([file]);
	return frames.flatMap((frame) =>
		layeredElements([frame, ...elementsIn(frame.fragment)], at, read, seen),
	);
}

describe("markup classes", () => {
	it("finds a textarea on a text step with no leading", () => {
		expect(
			textareasOnLabelLeading(
				'<textarea class="text-callout"></textarea>\n<textarea class="text-callout leading-normal"></textarea>\n<textarea class="field"></textarea>',
			),
		).toEqual(["<textarea> at line 1"]);
	});

	it.each(components)(
		"%s gives a textarea on a text step a leading of its own (docs/design-system.md, Tokens)",
		(file) => {
			expect(
				textareasOnLabelLeading(readFileSync(join(root, file), "utf8")),
			).toEqual([]);
		},
	);

	it("generates a utility the theme maps", () => {
		expect(
			["flex", "p-2", "text-body", "text-text-muted", "h-control"].map(utility),
		).toEqual([true, true, true, true, true]);
	});

	it("generates nothing for a step the reset removed", () => {
		expect(
			["p-7", "text-sm", "bg-white", "rounded-md", "shadow-xl"].map(utility),
		).toEqual([false, false, false, false, false]);
	});

	it.each(components)(
		"%s names only utilities or classes a stylesheet, script or test vouches for (docs/design-system.md, Tokens)",
		(file) => {
			expect(classOffences(join(root, file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s puts a static value in a stylesheet rule, not a style directive (docs/design-system.md, Guards)",
		(file) => {
			expect(staticStyleDirectives(join(root, file))).toEqual([]);
		},
	);

	it("finds a raw <button> inside a block", () => {
		expect(
			rawControls("<div>\n{#if open}\n<button>Go</button>\n{/if}\n</div>"),
		).toEqual(["<button> at line 3"]);
	});

	it.each([
		['<div role="button">Go</div>', '<div role="button"> at line 1'],
		['<div role="tab">Files</div>', '<div role="tab"> at line 1'],
		[
			"<span role={pressable ? 'button' : undefined}>Go</span>",
			'<span role="button"> at line 1',
		],
		[
			'<script>const role = "button";</script>\n<div {role}>Go</div>',
			'<div role="button"> at line 2',
		],
		[
			'<svelte:element this="a" role="tab">Files</svelte:element>',
			'<svelte:element role="tab"> at line 1',
		],
		[
			'<svelte:element this="button">Go</svelte:element>',
			'<svelte:element this="button"> at line 1',
		],
		[
			"<svelte:element this={href ? 'a' : 'button'}>Go</svelte:element>",
			'<svelte:element this="button"> at line 1',
		],
		["<summary>More</summary>", "<summary> at line 1"],
		[
			'<svelte:element this="summary">More</svelte:element>',
			'<svelte:element this="summary"> at line 1',
		],
	])("finds %s, a control drawn outside a primitive", (markup, offence) => {
		expect(rawControls(markup)).toEqual([offence]);
	});

	it.each([
		["<div role={role}>Go</div>", "<div role={…}> at line 1"],
		[
			'<script>const role = $derived(on ? "button" : undefined);</script>\n<div {role}>Go</div>',
			"<div role={…}> at line 2",
		],
		[
			"<svelte:element this={tag}>Go</svelte:element>",
			"<svelte:element this={…}> at line 1",
		],
		[
			'<script>let tag = "button";</script>\n<svelte:element this={tag}>Go</svelte:element>',
			"<svelte:element this={…}> at line 2",
		],
	])("finds %s, which can be a control for all it shows", (markup, offence) => {
		expect(rawControls(markup)).toEqual([offence]);
	});

	it.each([
		["<textarea></textarea>", "<textarea> at line 1"],
		["<input>", "<input> at line 1"],
		['<input type="text">', '<input type="text"> at line 1'],
		['<input type="search">', '<input type="search"> at line 1'],
		[
			"<input type={masked ? 'password' : 'text'}>",
			'<input type="password"> at line 1',
		],
		["<input type={kind}>", "<input type={…}> at line 1"],
		["<input type>", '<input type=""> at line 1'],
		['<input type="">', '<input type=""> at line 1'],
		['<input type="Text">', '<input type="Text"> at line 1'],
		['<input type="number">', '<input type="number"> at line 1'],
		['<input type="date">', '<input type="date"> at line 1'],
		['<input type="submit">', '<input type="submit"> at line 1'],
		['<input type="frob">', '<input type="frob"> at line 1'],
		[
			'<svelte:element this="textarea"></svelte:element>',
			'<svelte:element this="textarea"> at line 1',
		],
		[
			'<svelte:element this="input"></svelte:element>',
			'<svelte:element this="input"> at line 1',
		],
		['<input type="checkbox">', '<input type="checkbox"> at line 1'],
		['<input type="RADIO">', '<input type="RADIO"> at line 1'],
		['<input type="range">', '<input type="range"> at line 1'],
		[
			'<svelte:element this="input" type="checkbox"></svelte:element>',
			'<svelte:element this="input"> at line 1',
		],
		['<progress value="40" max="100"></progress>', "<progress> at line 1"],
		["<details><p>More</p></details>", "<details> at line 1"],
		["<select><option>Pick</option></select>", "<select> at line 1"],
		[
			'<svelte:element this="progress"></svelte:element>',
			'<svelte:element this="progress"> at line 1',
		],
	])(
		"finds %s, a field or button drawn outside a primitive",
		(markup, offence) => {
			expect(rawControls(markup)).toEqual([offence]);
		},
	);

	it.each([
		'<div role="menu"></div>',
		'<svelte:element this="div"></svelte:element>',
		"<Row role={role} />",
		'<input type="hidden">',
		"<TextField />",
		'<Progress value={40} label="Update download" />',
		'<Disclosure label="More" />',
	])("leaves %s, which is no control", (markup) => {
		expect(rawControls(markup)).toEqual([]);
	});

	it("lists the controls in the order the file writes them", () => {
		expect(
			rawControls(
				'<svelte:element this="button"></svelte:element>\n<button>Go</button>',
			),
		).toEqual([
			'<svelte:element this="button"> at line 1',
			"<button> at line 2",
		]);
	});

	it.each(components.filter((file) => !file.startsWith(PRIMITIVES)))(
		"%s draws a control through a primitive from src/lib/ui, not a raw <button>, text field, role or <svelte:element> (docs/design-system.md, Primitives)",
		(file) => {
			expect(rawControls(readFileSync(join(root, file), "utf8"))).toEqual([]);
		},
	);

	it.each([
		[
			"<style>\n.a > :global(textarea) { color: red; }\n</style>",
			".a > :global(textarea) sets color at line 2",
		],
		[
			"<style>\n.a :global(input) {\n\tfont-size: 1px;\n\tline-height: 2;\n}\n</style>",
			[
				".a :global(input) sets font-size at line 2",
				".a :global(input) sets line-height at line 2",
			],
		],
		[
			"<style>\n.a > :global(textarea)::placeholder { opacity: 1; }\n</style>",
			".a > :global(textarea)::placeholder sets opacity at line 2",
		],
		[
			"<style>\n@media (forced-colors: none) {\n\t.a > :global(textarea[data-p]) { caret-color: red; }\n}\n</style>",
			".a > :global(textarea[data-p]) sets caret-color at line 3",
		],
		[
			"<style>\n.a > :global(button) { box-shadow: none; }\n</style>",
			".a > :global(button) sets box-shadow at line 2",
		],
	])(
		"finds %s, a rule restyling what a primitive draws",
		(markup, offences) => {
			expect(restyledPrimitives(markup)).toEqual([offences].flat());
		},
	);

	it.each([
		"<style>\n.a > :global(textarea) { max-height: 60vh; grid-area: 1 / 1; padding: 0; }\n</style>",
		"<style>\n.a:has(:global(input)) { color: red; }\n</style>",
		"<style>\n.a :global(p) { color: red; }\n</style>",
		"<style>\n.a { color: red; }\n</style>",
		"<p>No style</p>",
	])("leaves %s, which places a box or styles its own", (markup) => {
		expect(restyledPrimitives(markup)).toEqual([]);
	});

	it.each(components.filter((file) => !file.startsWith(PRIMITIVES)))(
		"%s places and sizes a primitive's element but leaves how it looks to the primitive (docs/design-system.md, Primitives)",
		(file) => {
			expect(
				restyledPrimitives(readFileSync(join(root, file), "utf8")),
			).toEqual([]);
		},
	);

	it.each([
		[
			"input::placeholder,\ntextarea::placeholder {\n\topacity: 1;\n}",
			"input::placeholder, textarea::placeholder sets opacity at line 1",
		],
		[
			"@media (forced-colors: none) {\n\ttextarea { font-size: 1px; }\n}",
			"textarea sets font-size at line 2",
		],
	])(
		"finds %s, a global rule outside a layer restyling what a primitive draws",
		(css, offence) => {
			expect(unlayeredRestyles(css)).toEqual([offence]);
		},
	);

	it.each([
		"@layer base {\n\tinput::placeholder { color: red; }\n}",
		":where(.a :not(input, textarea))::selection { color: red; }",
		'.md li input[type="checkbox"] { margin-right: 1px; }',
		'.md li:has(> input[type="checkbox"]) { list-style: none; }',
		".a { color: red; }",
	])(
		"leaves %s, a default under the utilities or no primitive's look",
		(css) => {
			expect(unlayeredRestyles(css)).toEqual([]);
		},
	);

	it.each(files(root, ".css").map((file) => relative(root, file)))(
		"%s styles a primitive's element only from a layer, under the primitive's utilities (docs/design-system.md, Primitives)",
		(file) => {
			expect(unlayeredRestyles(readFileSync(join(root, file), "utf8"))).toEqual(
				[],
			);
		},
	);

	describe("inside a foreignObject", () => {
		const SCRATCH = join(root, "Scratch.svelte");
		const LABEL = join(root, "lib/ui/Label.svelte");
		const reading =
			(sources: Record<string, string>): Read =>
			(file) =>
				sources[file] ?? readSource(file);
		const inFrame = (markup: string, script = "", style = "") =>
			layeredInForeignObjects(
				SCRATCH,
				reading({
					[SCRATCH]: `<script>${script}</script><svg><foreignObject>${markup}</foreignObject></svg><style>${style}</style>`,
				}),
			);

		it.each([
			['<span class="opacity-50"></span>', "opacity-50 on <span>"],
			['<span class="animate-pulse"></span>', "animate-pulse on <span>"],
			["<span class:relative={on}></span>", "class:relative on <span>"],
			['<span style:transform="scale(2)"></span>', "style:transform on <span>"],
			["<span style:opacity={o}></span>", "style:opacity on <span>"],
			['<span style="top: 50%; opacity: 50%"></span>', "style on <span>"],
			['<span style="color: red; {extra}"></span>', "style={…} on <span>"],
			["<span class={c}></span>", "class={…} on <span>"],
			["<span transition:fade></span>", "transition:fade on <span>"],
			["<span in:fly></span>", "in:fly on <span>"],
			[
				'<svelte:element this="span" class="relative" />',
				"relative on <svelte:element>",
			],
			['<g opacity="0.5"></g>', "opacity= on <g>"],
		])("finds %s", (markup, offence) => {
			expect(inFrame(markup)).toEqual([`${offence} at Scratch.svelte:1`]);
		});

		it("finds a class the component's own stylesheet gives a layer", () => {
			expect(
				inFrame(
					'<span class="dim"></span>',
					"",
					".dim:hover { opacity: 0.5; }",
				),
			).toEqual(["dim on <span> at Scratch.svelte:1"]);
		});

		it("finds a layer on the frame itself", () => {
			expect(
				layeredInForeignObjects(
					SCRATCH,
					reading({
						[SCRATCH]:
							'<svg><foreignObject class="opacity-50"></foreignObject></svg>',
					}),
				),
			).toEqual(["opacity-50 on <foreignObject> at Scratch.svelte:1"]);
		});

		it("reads a component placed there whole", () => {
			expect(
				layeredInForeignObjects(
					SCRATCH,
					reading({
						[SCRATCH]:
							'<script>import Label from "./lib/ui/Label.svelte";</script><svg><foreignObject><Label /></foreignObject></svg>',
						[LABEL]: '<div>\n<span class="relative"></span></div>',
					}),
				),
			).toEqual(["relative on <span> at lib/ui/Label.svelte:2"]);
		});

		it("finds a component it cannot read", () => {
			expect(
				inFrame("<Icon />", 'import Icon from "@lucide/svelte/icons/tag";'),
			).toEqual([
				"<Icon> at Scratch.svelte:1, a component this guard cannot read",
			]);
		});

		it.each([
			'<span class="block overflow-hidden shadow-lg z-10"></span>',
			'<span style="position: static; transform: none; opacity: 1"></span>',
			'<span class="opacity-100 isolation-auto"></span>',
			'<span style:color={c} style:transform="none"></span>',
			'<script>import HitArea from "./lib/ui/HitArea.svelte";</script><svg><foreignObject><HitArea aria-label="a" shape="pill" /></foreignObject></svg>',
		])("leaves %s, which paints in place", (markup) => {
			const source = markup.startsWith("<script>")
				? markup
				: `<svg><foreignObject>${markup}</foreignObject></svg>`;
			expect(
				layeredInForeignObjects(SCRATCH, reading({ [SCRATCH]: source })),
			).toEqual([]);
		});

		it("leaves a layer outside every foreignObject", () => {
			expect(
				layeredInForeignObjects(
					SCRATCH,
					reading({
						[SCRATCH]:
							'<svg class="opacity-50"><g opacity="0.5"><foreignObject><span></span></foreignObject></g></svg><span class="relative"></span>',
					}),
				),
			).toEqual([]);
		});
	});

	it.each([
		['<span>{open ? "▼" : "▶"}</span>', ['"▼" at line 1', '"▶" at line 1']],
		["<span>●</span>", ['"●" at line 1']],
		["<span>✓ Saved</span>", ['"✓" at line 1']],
		["<span>⚠</span>", ['"⚠" at line 1']],
		['<script>\nconst CARET = "◆";\n</script>', ['"◆" at line 2']],
		[
			'<style>\n.mark::before {\n\tcontent: "▸";\n}\n</style>',
			['"▸" at line 3'],
		],
	])("finds the symbol a component types in %s", (source, offences) => {
		expect(typedSymbols(source)).toEqual(offences);
	});

	it.each([
		"<!-- the ▶ the header drew -->",
		"<script>\n// the ▶ the header drew\n</script>",
		"<style>\n/* the ▶ the header drew */\n</style>",
		'<span aria-label="old → new">→</span>',
		"<span>{width} × {height} pixels</span>",
	])("leaves %s, which types no symbol", (source) => {
		expect(typedSymbols(source)).toEqual([]);
	});

	it.each([
		["<ArrowUp size={11} />", ["<ArrowUp size={11}> at line 1"]],
		[
			'<div>\n\t<GitCommitHorizontal\n\t\tsize={13}\n\t\tclass="shrink-0"\n\t/>\n</div>',
			["<GitCommitHorizontal size={13}> at line 2"],
		],
		[
			"<MessageSquare size={12} strokeWidth={2.5} />",
			["<MessageSquare strokeWidth> at line 1"],
		],
	])("finds the glyph off the icon scale in %s", (source, offences) => {
		expect(offScaleGlyphs(source)).toEqual(offences);
	});

	it.each([
		"<X size={12} />",
		"<Check size={14} />",
		"<Settings2 size={16} />",
		'<Button size="sm">Save</Button>',
		"<StateGlyph {size} />",
		"<Avatar name={author} size={22} />",
	])("leaves %s, which keeps to the icon scale", (source) => {
		expect(offScaleGlyphs(source)).toEqual([]);
	});

	it.each([
		['<div class="rounded shadow-lg">', ["shadow-lg at line 1"]],
		[
			'<script>\nconst PANEL = "border shadow-md";\n</script>',
			["shadow-md at line 2"],
		],
		[
			"<style>\n.menu {\n\tbox-shadow: var(--shadow-md);\n}\n</style>",
			["var(--shadow-md) at line 3"],
		],
		[
			"<style>\n.panel {\n\tbox-shadow: var(--shadow-2);\n}\n</style>",
			["var(--shadow-2) at line 3"],
		],
	])("finds the raised shadow drawn by hand in %s", (source, offences) => {
		expect(raisedShadows(source)).toEqual(offences);
	});

	it.each([
		'<Popover role="menu" />',
		'<div class="shadow-sm shadow-hairline shadow-field">',
		"<!-- a shadow-lg once drew this -->",
		"<style>\n/* var(--shadow-md) */\n.bar { box-shadow: var(--shadow-sm); }\n</style>",
	])("leaves %s, which raises nothing over the app", (source) => {
		expect(raisedShadows(source)).toEqual([]);
	});

	const CHEVRONS =
		'<script>\nimport ChevronDown from "@lucide/svelte/icons/chevron-down";\nimport ChevronRight from "@lucide/svelte/icons/chevron-right";\n</script>\n';

	it.each([
		[
			`${CHEVRONS}{#if open}\n\t<ChevronDown size={12} />\n{:else}\n\t<ChevronRight size={12} />\n{/if}`,
			["{#if} at line 5"],
		],
		[
			`${CHEVRONS}<span>\n{#if folded}<ChevronRight size={12} />{:else}<ChevronDown size={12} />{/if}\n</span>`,
			["{#if} at line 6"],
		],
	])("finds the fold drawn by hand in %s", (source, offences) => {
		expect(handDrawnFolds(source)).toEqual(offences);
	});

	it.each([
		`${CHEVRONS}<FoldChevron {open} />`,
		`${CHEVRONS}{#if open}<ChevronDown size={12} />{/if}`,
		`${CHEVRONS}{#if ours}<ChevronLeft size={12} />{:else}<ChevronRight size={12} />{/if}`,
		"{#if open}<Down size={12} />{:else}<Right size={12} />{/if}",
	])("leaves %s, which draws no fold by hand", (source) => {
		expect(handDrawnFolds(source)).toEqual([]);
	});

	it.each([
		[
			"<style>\n@keyframes turn {\n\tto {\n\t\ttransform: rotate(360deg);\n\t}\n}\n</style>",
			["turn"],
		],
		[
			"@keyframes whirl { from { rotate: 0deg; } to { rotate: 1turn; } }",
			["whirl"],
		],
	])("finds the spin a stylesheet keys in %s", (source, offences) => {
		expect(spinningKeyframes(source)).toEqual(offences);
	});

	it("leaves keyframes that fade rather than turn", () => {
		const flash =
			"@keyframes flash {\n\t0% {\n\t\tbackground-color: var(--color-hunk-flash);\n\t}\n}";

		expect(spinningKeyframes(flash)).toEqual([]);
	});

	it.each([
		[
			".row { box-shadow: inset 2px 0 0 var(--color-accent); }",
			["inset 2px 0 var(--color-accent) at line 1"],
		],
		[
			".tab {\n\tbox-shadow:\n\t\tinset 0 -1px 0 var(--color-border),\n\t\tinset 0 -2px 0 var(--color-warning);\n}",
			["inset 0 -2px var(--color-warning) at line 4"],
		],
		[
			".list { box-shadow: inset 2px 0 var(--color-accent); }",
			["inset 2px 0 var(--color-accent) at line 1"],
		],
		[
			'<div style:box-shadow="inset 3px 0 0 {isMerge ? "var(--color-banner-warning-border)" : "var(--color-banner-info-border)"}"></div>',
			[
				'inset 3px 0 {isMerge ? "var(--color-banner-warning-border)" : "var(--color-banner-info-border)"} at line 1',
			],
		],
		[
			".row-focused {\n\tborder-left: 2px solid var(--color-accent-alt);\n}",
			["border-left var(--color-accent-alt) at line 2"],
		],
		[
			".added { border-inline-start-color: var(--color-success); }",
			["border-inline-start-color var(--color-success) at line 1"],
		],
	])("finds the one-edge bar a stylesheet draws in %s", (source, offences) => {
		expect(oneEdgeRules(source)).toEqual(offences);
	});

	it.each([
		".field { box-shadow: inset 0 0 0 1px var(--color-accent); }",
		".bar { box-shadow: inset 0 -1px 0 var(--color-border); }",
		".card { box-shadow: 0 1px 2px var(--color-backdrop); }",
		".row { outline: 2px solid var(--color-accent); }",
		".pill { border: 1px solid var(--color-accent-border); }",
		".cell { border-left: 1px solid var(--color-border); }",
		".range {\n\tbox-shadow:\n\t\tinset 1px 0 0 var(--color-accent-border),\n\t\tinset -1px 0 0 var(--color-accent-border);\n}",
		".range-first {\n\tbox-shadow:\n\t\tinset 1px 0 0 var(--color-accent-border),\n\t\tinset -1px 0 0 var(--color-accent-border),\n\t\tinset 0 1px 0 var(--color-accent-border);\n}",
	])("leaves %s, which marks no state along one edge", (source) => {
		expect(oneEdgeRules(source)).toEqual([]);
	});

	it.each([
		[
			'<button class="border-b-2 border-transparent aria-selected:border-accent">Tab</button>',
			["<button> border-b-2 border-accent at line 1"],
		],
		[
			'<script>\nconst ROW = "border-l-2 border-warning";\n</script>\n\n<div class={ROW}></div>',
			["<div> border-l-2 border-warning at line 5"],
		],
		[
			'<div class="border-l" class:border-accent={on}></div>',
			["<div> border-l border-accent at line 1"],
		],
	])("finds the one-edge bar markup draws in %s", (source, offences) => {
		expect(oneEdgeClasses(source)).toEqual(offences);
	});

	it.each([
		'<div class="border border-accent"></div>',
		'<div class="border-b border-border"></div>',
		'<div class="ring-1 ring-inset ring-warning"></div>',
	])("leaves %s, which marks no state along one edge", (source) => {
		expect(oneEdgeClasses(source)).toEqual([]);
	});

	/** One-edge marks that are not a state drawn along a box's edge. A diff
	 *  line's gutter rails its add or delete beside its tint, so the change
	 *  survives grayscale where the tint alone would not, the convention every
	 *  diff view keeps, and a rendered-markdown block a diff added or removed
	 *  rails the same way. */
	const DIFF_RAILS = [
		"inset 3px 0 var(--color-diff-add)",
		"inset 3px 0 var(--color-diff-delete)",
		"border-left-color var(--color-diff-add)",
		"border-left-color var(--color-diff-delete)",
	];
	/** A one-edge mark that is the whole of a mark, by file. */
	const LINES: Record<string, readonly string[]> = {
		// The merge output's seam is an element as thin as its rule, drawn
		// between two lines where a conflict with nothing taken sits.
		"components/merge/MergeOutput.svelte": ["border-top var(--color-warning)"],
	};

	it.each([
		...components,
		...files(root, ".css").map((file) => relative(root, file)),
	])(
		"%s marks a state across the whole box, never with a bar along one edge (docs/design-system.md, Principles)",
		(file) => {
			const source = readFileSync(join(root, file), "utf8");
			const allowed = [...DIFF_RAILS, ...(LINES[file] ?? [])];

			const offences = [
				...oneEdgeRules(source),
				...(file.endsWith(".svelte") ? oneEdgeClasses(source) : []),
			].filter((offence) => !allowed.some((rail) => offence.startsWith(rail)));

			expect(offences).toEqual([]);
		},
	);

	it.each([
		[
			'<button class="hover:bg-accent hover:text-on-accent">Item</button>',
			[
				"<button> hover:bg-accent at line 1",
				"<button> hover:text-on-accent at line 1",
			],
		],
		[
			'<script>\nconst PRESSED = "enabled:aria-pressed:bg-accent-bg";\n</script>\n\n<button class={PRESSED}></button>',
			["<button> enabled:aria-pressed:bg-accent-bg at line 5"],
		],
		[
			'<div role="option" class="aria-selected:border-accent-border"></div>',
			["<div> aria-selected:border-accent-border at line 1"],
		],
	])(
		"finds the accent markup paints a hover or a selection in %s",
		(source, offences) => {
			expect(accentStateClasses(source)).toEqual(offences);
		},
	);

	it.each([
		'<button class="focus-visible:outline-accent hover:bg-hover"></button>',
		'<span class="text-accent"></span>',
		'<button class="hover:text-text-strong aria-selected:bg-selected-row"></button>',
	])("leaves %s, which keeps the accent off hover and selection", (source) => {
		expect(accentStateClasses(source)).toEqual([]);
	});

	it.each([
		[
			".item:hover { background: var(--color-accent); }",
			[".item:hover var(--color-accent) at line 1"],
		],
		[
			'.row[aria-selected="true"] {\n\tcolor: var(--color-accent-strong);\n}',
			['.row[aria-selected="true"] var(--color-accent-strong) at line 2'],
		],
		[
			".diff-line.in-selection::before { background: var(--color-accent-bg); }",
			[".diff-line.in-selection::before var(--color-accent-bg) at line 1"],
		],
		[
			"<style>\n.card-cursor {\n\tborder-color: var(--color-accent);\n}\n</style>",
			[".card-cursor var(--color-accent) at line 3"],
		],
	])(
		"finds the accent a stylesheet paints a hover or a selection in %s",
		(source, offences) => {
			expect(accentStateRules(source)).toEqual(offences);
		},
	);

	it.each([
		".item:focus-visible { outline: 2px solid var(--color-accent); }",
		".radio[data-checked] { border-color: var(--color-accent); }",
		".find-match { background-color: var(--color-accent); }",
		"<script>\nif (row.selected) { tone = 'var(--color-accent)'; }\n</script>",
	])("leaves %s, which keeps the accent off hover and selection", (source) => {
		expect(accentStateRules(source)).toEqual([]);
	});

	/** A control the accent fills at rest, which deepens its own fill under the
	 *  pointer rather than taking the accent on, by file. */
	const ACCENT_AT_REST: Record<string, readonly string[]> = {
		// The primary button is the one solid accent action of its surface.
		"lib/ui/Button.svelte": ["<button> hover:bg-accent-strong"],
		// The accent chip names a commit's first parent in its tint.
		"lib/ui/Chip.svelte": ["<button> hover:bg-chip-accent-bg-hover"],
	};

	it.each([
		...components,
		...files(root, ".css").map((file) => relative(root, file)),
	])(
		"%s paints hover and selection in neutral steps, never in the accent (docs/design-system.md, Principles)",
		(file) => {
			const source = readFileSync(join(root, file), "utf8");
			const allowed = ACCENT_AT_REST[file] ?? [];

			const offences = [
				...accentStateRules(source),
				...(file.endsWith(".svelte") ? accentStateClasses(source) : []),
			].filter((offence) => !allowed.some((own) => offence.startsWith(own)));

			expect(offences).toEqual([]);
		},
	);

	it.each(components)(
		"%s draws an icon from lucide, never a symbol typed as text (docs/design-system.md, Principles)",
		(file) => {
			expect(typedSymbols(readFileSync(join(root, file), "utf8"))).toEqual([]);
		},
	);

	/** Glyphs off the icon scale that hold another role, by file. */
	const OFF_SCALE_ROLES: Record<string, readonly string[]> = {
		// The graph's ref pill sets its label at the caption step and lays out
		// its width from ICON_WIDTH in src/lib/graph-constants.ts, so its glyph
		// moves with that layout, not with the scale.
		"components/RefPillFullName.svelte": ["<RefIcon size={10}>"],
		"components/RefPillList.svelte": ["<RefIcon size={10}>"],
	};

	it.each(components)(
		"%s draws its glyphs at 12, 14 or 16 with lucide's own stroke (docs/design-system.md, Principles)",
		(file) => {
			const allowed = OFF_SCALE_ROLES[file] ?? [];

			const offences = offScaleGlyphs(
				readFileSync(join(root, file), "utf8"),
			).filter((offence) => !allowed.some((role) => offence.startsWith(role)));

			expect(offences).toEqual([]);
		},
	);

	it.each(components.filter((file) => !file.startsWith(PRIMITIVES)))(
		"%s takes a surface that floats from Popover rather than raising one itself (docs/design-system.md, Primitives)",
		(file) => {
			expect(raisedShadows(readFileSync(join(root, file), "utf8"))).toEqual([]);
		},
	);

	it.each(components.filter((file) => file !== "lib/ui/FoldChevron.svelte"))(
		"%s leads a fold with FoldChevron rather than swapping chevrons itself (docs/design-system.md, Principles)",
		(file) => {
			expect(handDrawnFolds(readFileSync(join(root, file), "utf8"))).toEqual(
				[],
			);
		},
	);

	it.each([
		...components,
		...files(root, ".css")
			.map((file) => relative(root, file))
			.filter((file) => file !== "app.css"),
	])(
		"%s turns the app's spinner rather than keying a spin of its own (docs/design-system.md, Principles)",
		(file) => {
			expect(spinningKeyframes(stripped(join(root, file)))).toEqual([]);
		},
	);

	it("finds a Button whose label says its work is under way", () => {
		expect(
			underWayLabels('<Button>\n{saving ? "Saving…" : "Save"}\n</Button>'),
		).toEqual(["Button at line 1"]);
	});

	it("leaves a Button whose label names a dialog it opens", () => {
		expect(
			underWayLabels('<Button>{review ? "Review and Save…" : "Save"}</Button>'),
		).toEqual([]);
	});

	it.each(components)(
		"%s holds a running button with busy rather than swapping its label (docs/design-system.md, Principles)",
		(file) => {
			expect(underWayLabels(readFileSync(join(root, file), "utf8"))).toEqual(
				[],
			);
		},
	);

	it.each(components)(
		"%s greys a disabled control rather than fading it (docs/design-system.md, Principles)",
		(file) => {
			expect(disabledFades(join(root, file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s leaves a field's caret in its text color, which marks the focus without the accent (docs/design-system.md, Principles)",
		(file) => {
			expect(caretColors(join(root, file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s draws nothing inside a foreignObject that WebKit paints in a layer of its own, which a page zoom moves off its box (TRUNK-421)",
		(file) => {
			expect(layeredInForeignObjects(join(root, file))).toEqual([]);
		},
	);
});
