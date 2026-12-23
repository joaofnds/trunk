import { readFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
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
	[...css.matchAll(DECLARATION)].some(([, property, value]) =>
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
