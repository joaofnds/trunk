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
const lineOf = (source: string, element: AST.ElementLike) =>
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
/** The types an `<input>` may take outside the primitives: `hidden` draws
 *  nothing, and a checkbox, a radio and a range have no primitive yet. Every
 *  other type draws a field or a button, and a missing, empty or unknown type
 *  draws a text field. */
const UNGUARDED_TYPES = ["hidden", "checkbox", "radio", "range"];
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
	if (element.type === "RegularElement" && element.name === "button") {
		marks.push("<button>");
	}

	if (element.type === "RegularElement" && element.name === "textarea") {
		marks.push("<textarea>");
	}

	if (element.type === "RegularElement" && element.name === "summary") {
		marks.push("<summary>");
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
		for (const tag of ["button", "textarea", "summary"]) {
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

/** A control written where a primitive should be: a `<button>`, a
 *  `<textarea>`, an `<input>` of any type but the unguarded ones, an element a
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
		["<details><summary>More</summary></details>", "<summary> at line 1"],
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
		'<input type="checkbox">',
		'<input type="RADIO">',
		'<input type="range">',
		'<input type="hidden">',
		'<svelte:element this="input" type="checkbox"></svelte:element>',
		"<TextField />",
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

	it.each(components)(
		"%s draws an icon from lucide, never a symbol typed as text (docs/design-system.md, Principles)",
		(file) => {
			expect(typedSymbols(readFileSync(join(root, file), "utf8"))).toEqual([]);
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
