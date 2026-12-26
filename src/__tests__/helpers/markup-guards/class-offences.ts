import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { type AST, parse } from "svelte/compiler";
import { OPAQUE, UNREAD, words } from "./class-strings.js";
import { drawnAttributes } from "./drawn-attributes.js";
import { descendants, type Node } from "./markup-tree.js";
import { files, root, stylesheets, stylesOf } from "./source-files.js";
import { utility } from "./theme-utilities.js";

/** Tailwind's variant anchors. `group` emits nothing itself; `group-hover:` reads it.
 *  A named one, `group/head`, is read only by `group-hover/head:`, so a group
 *  nested in another answers to its own pointer. */
const MARKERS = new Set(["group", "peer"]);
const NAMED_MARKER = /^(?:group|peer)\/[a-z][a-z-]*$/;

const SELECTOR = /["'`](?:[^"'`]*[\s>,(+~])?\.(-?[a-zA-Z_][\w-]*)/g;
const selected = (source: string) =>
	Array.from(source.matchAll(SELECTOR)).map(([, name]) => name);

const hooks = new Set(
	[
		...files(root, ".ts"),
		...files(resolve(process.cwd(), "tests"), ".ts"),
	].flatMap((file) => selected(readFileSync(file, "utf8"))),
);
const globalClasses = new Set(
	stylesheets.flatMap((file) =>
		Array.from(stylesOf(file).matchAll(/\.(-?[a-zA-Z_][\w-]*)/g)).map(
			([, name]) => name,
		),
	),
);

const isClassSelector = (node: Node): node is Node & AST.CSS.ClassSelector =>
	node.type === "ClassSelector";

function declaredClasses(file: string): Set<string> {
	const source = readFileSync(file, "utf8");
	const ast = parse(source, { modern: true });
	const own = descendants(ast.css, "ClassSelector")
		.filter(isClassSelector)
		.map((selector) => selector.name);
	const script = ast.instance
		? source.slice(ast.instance.start, ast.instance.end)
		: "";

	return new Set([
		...globalClasses,
		...hooks,
		...MARKERS,
		...own,
		...selected(script),
	]);
}

export function classOffences(file: string): string[] {
	const declared = declaredClasses(file);
	const { attributes, bindings } = drawnAttributes(file);
	const offences = attributes.flatMap((attribute) => {
		if (attribute.type === "ClassDirective") {
			const { name } = attribute;
			return vouchedFor(name, declared) ? [] : [`class:${name}`];
		}

		if (attribute.type !== "Attribute" || attribute.name !== "class") return [];

		return words(attribute.value, bindings).flatMap((word) =>
			wordOffences(word, declared),
		);
	});

	return Array.from(new Set(offences));
}

const vouchedFor = (word: string, declared: Set<string>) =>
	declared.has(word) || NAMED_MARKER.test(word) || utility(word);

/** A utility that writes a layer over the whole window or a pane as a number,
 *  where only a name says what it stands over. */
export const numbersALayer = (word: string) => /(?:^|:)-?z-\d{2,}$/.test(word);

function wordOffences(word: string, declared: Set<string>): string[] {
	const shown = word.replaceAll(OPAQUE, UNREAD);
	if (/\[|\(--/.test(word)) {
		return [`${shown} (an arbitrary value; declare a token)`];
	}

	if (numbersALayer(word)) {
		return [`${shown} (a layer; read a --layer-* token)`];
	}

	if (!word.includes(OPAQUE)) return vouchedFor(word, declared) ? [] : [word];

	const prefix = word.slice(0, word.indexOf(OPAQUE));
	return Array.from(declared).some((name) => name.startsWith(prefix))
		? []
		: [`${shown} (no declared class starts with "${prefix}")`];
}
