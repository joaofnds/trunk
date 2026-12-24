import { readFileSync } from "node:fs";
import { dirname, relative, resolve } from "node:path";
import { type AST, parse } from "svelte/compiler";
import {
	OPAQUE,
	type Scope,
	scope,
	texts,
	UNREAD,
	words,
} from "./class-strings.js";
import { DECLARATION, RULE } from "./css-rules.js";
import { elementsIn, isStatic, lineOf } from "./markup-tree.js";
import { files, root, stripped } from "./source-files.js";
import { theme } from "./theme-utilities.js";

/** What makes WebKit paint an element through a layer of its own. Inside an
 *  svg `foreignObject` at a page zoom other than 1, that layer lands at its
 *  unzoomed size and place, off the element's box, and is never erased.
 *  Each entry was seen doing it in WKWebView except `mask`,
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

const layering = (property: string, value: string) =>
	LAYERING.has(property.toLowerCase()) &&
	!INERT.has(value.trim().toLowerCase());

const layers = (css: string) =>
	Array.from(css.matchAll(DECLARATION)).some(([, property, value]) =>
		layering(property, value),
	);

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

export type Read = (file: string) => string;
export const readSource: Read = (file) => readFileSync(file, "utf8");

/** What a component file knows about what it draws: the `const` bindings its
 *  class strings read, the classes its own `<style>` gives a layer, and the
 *  components it imports from this source tree. */
interface Drawing {
	readonly file: string;
	readonly source: string;
	readonly ast: AST.Root;
	readonly bindings: Scope;
	readonly layered: ReadonlySet<string>;
	readonly imports: ReadonlyMap<string, string>;
}

function importedComponents(file: string, ast: AST.Root): Map<string, string> {
	const imports = new Map<string, string>();
	const statements = [ast.module, ast.instance].flatMap(
		(script) => script?.content.body ?? [],
	);
	for (const statement of statements) {
		if (statement.type !== "ImportDeclaration") continue;
		const from = String(statement.source.value);
		if (!from.startsWith(".") || !from.endsWith(".svelte")) continue;

		const path = resolve(dirname(file), from);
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

/** What one attribute writes that can give its element a layer. A value the
 *  parser cannot read counts, since it can be anything. */
function layerMarks(
	attribute: AST.ElementLike["attributes"][number],
	at: Drawing,
): string[] {
	switch (attribute.type) {
		case "ClassDirective":
			return layeredClass(attribute.name, at)
				? [`class:${attribute.name}`]
				: [];
		case "StyleDirective":
			return layering(attribute.name, styleValue(attribute))
				? [`style:${attribute.name}`]
				: [];
		case "TransitionDirective":
			return [`${transitionKind(attribute)}:${attribute.name}`];
		case "AnimateDirective":
			return [`animate:${attribute.name}`];
		case "Attribute":
			return writtenMarks(attribute, at);
		default:
			return [];
	}
}

const layeredClass = (word: string, at: Drawing) =>
	at.layered.has(word) ||
	globallyLayered.has(word) ||
	layers(theme.candidatesToCss([word])[0] ?? "");

const styleValue = ({ value }: AST.StyleDirective) =>
	isStatic(value) ? value.map((chunk) => chunk.data).join("") : OPAQUE;

function transitionKind({ intro, outro }: AST.TransitionDirective): string {
	if (intro && outro) return "transition";
	return intro ? "in" : "out";
}

function writtenMarks({ name, value }: AST.Attribute, at: Drawing): string[] {
	const written = texts(value, at.bindings);
	const unread = written.some((text) => text.includes(OPAQUE));
	switch (name) {
		case "class":
			return unread
				? [`class=${UNREAD}`]
				: words(value, at.bindings).filter((word) => layeredClass(word, at));
		case "style":
			if (unread) return [`style=${UNREAD}`];
			return written.some(layers) ? ["style"] : [];
		default:
			return written.some((text) => layering(name, text)) ? [`${name}=`] : [];
	}
}

/** Every mark on the given elements, and in every component among them, read
 *  whole, since all a component draws lands where it is placed. */
function layeredElements(
	elements: readonly AST.ElementLike[],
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
		if (!file) {
			return [...marks, `${where}, a component this guard cannot read`];
		}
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
export function layeredInForeignObjects(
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
