import { dirname, join, resolve } from "node:path";
import { parse } from "svelte/compiler";
import { lineAt } from "../../../../scripts/source-text.js";
import { drawnElements } from "./drawn-elements.js";
import { descendants, type Node } from "./markup-tree.js";
import { root } from "./source-files.js";

/** The module whose `markup` reads a Markup, the one shape a reply from another
 *  machine has sanitized again on its arrival here. */
const MARKUP_MODULE = join(root, "lib", "markup.js");

/** The `{@html}` tags of the component at `path` that inject anything but what
 *  that module's `markup` read. */
export function bareHtmlTags(
	path: string,
	{ source }: { readonly source: string },
): string[] {
	const tree = parse(source, { modern: true });
	const sanctioned =
		importsMarkup(join(root, path), [tree.instance, tree.module]) &&
		!rebindsMarkup(tree.fragment);

	return descendants(tree.fragment, "HtmlTag")
		.filter((tag) => !(sanctioned && injectsMarkup(tag)))
		.map((tag) => `{@html} at line ${lineAt(source, Number(tag.start))}`);
}

function binds(pattern: unknown, name: string): boolean {
	return descendants(pattern, "Identifier").some((id) => id.name === name);
}

function importsMarkup(file: string, script: unknown): boolean {
	return descendants(script, "ImportDeclaration").some((declaration) => {
		const source = String((declaration.source as Node).value);
		const path = resolve(dirname(file), source);
		const specifiers = declaration.specifiers as Node[];

		return (
			path === MARKUP_MODULE &&
			specifiers.some(
				(specifier) =>
					specifier.type === "ImportSpecifier" &&
					(specifier.imported as Node).name === "markup" &&
					(specifier.local as Node).name === "markup",
			)
		);
	});
}

function rebindsMarkup(fragment: unknown): boolean {
	const eachBindings = descendants(fragment, "EachBlock").flatMap((each) => [
		each.context,
		each.index,
	]);
	const snippetParameters = descendants(fragment, "SnippetBlock").map(
		(snippet) => snippet.parameters,
	);
	const constants = descendants(fragment, "ConstTag").map(
		(tag) => (tag.declaration as Node).declarations,
	);

	return [...eachBindings, ...snippetParameters, ...constants].some(
		(pattern) =>
			typeof pattern === "string"
				? pattern === "markup"
				: binds(pattern, "markup"),
	);
}

function injectsMarkup(tag: Node): boolean {
	const expression = tag.expression as Node;
	if (expression.type !== "CallExpression") return false;

	const callee = expression.callee as Node;
	const [argument, ...rest] = expression.arguments as Node[];
	return (
		callee.type === "Identifier" &&
		callee.name === "markup" &&
		argument !== undefined &&
		argument.type !== "ObjectExpression" &&
		rest.length === 0
	);
}

const MARKUP_SINKS = new Set(["innerHTML", "outerHTML", "srcdoc"]);

/** The bindings and attributes that write HTML past `{@html}`. */
export function markupSinks(source: string): string[] {
	return drawnElements(source).flatMap((element) =>
		element.names
			.filter((name) => MARKUP_SINKS.has(name))
			.map((name) => element.offence(name)),
	);
}
