import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { type AST, parse } from "svelte/compiler";
import { OPAQUE, UNREAD, words } from "./class-strings.js";
import { drawnAttributes } from "./drawn-attributes.js";
import { descendants, type Node } from "./markup-tree.js";
import { files, root, stripped } from "./source-files.js";
import { utility } from "./theme-utilities.js";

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

const isClassSelector = (node: Node): node is Node & AST.CSS.ClassSelector =>
	node.type === "ClassSelector";

/** Every class something outside the markup vouches for: a stylesheet, the
 *  component's own `<style>`, or a selector in a script or a test. */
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
	const vouched = (word: string) =>
		declared.has(word) || NAMED_MARKER.test(word) || utility(word);
	const offences = new Set<string>();
	for (const attribute of attributes) {
		if (attribute.type === "ClassDirective" && !vouched(attribute.name)) {
			offences.add(`class:${attribute.name}`);
		}
		if (attribute.type !== "Attribute" || attribute.name !== "class") continue;
		for (const word of words(attribute.value, bindings)) {
			const shown = word.replaceAll(OPAQUE, UNREAD);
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
