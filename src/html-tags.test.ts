import { readdirSync, readFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { parse } from "svelte/compiler";
import { describe, expect, it } from "vitest";

const root = resolve(process.cwd(), "src");

/** The module whose `markup` reads a Markup, the one shape a reply from another
 *  machine has sanitized again on its arrival here. */
const MARKUP_MODULE = join(root, "lib", "markup.js");

function components(dir: string): string[] {
	return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
		const full = join(dir, entry.name);
		if (entry.isDirectory()) return components(full);
		return entry.name.endsWith(".svelte") ? [full] : [];
	});
}

type Node = { type: string; [key: string]: unknown };
const isNode = (value: unknown): value is Node =>
	typeof value === "object" && value !== null && "type" in value;

function nodes(tree: unknown, type: string, found: Node[] = []): Node[] {
	if (Array.isArray(tree)) {
		for (const child of tree) nodes(child, type, found);
		return found;
	}
	if (!isNode(tree)) return found;

	if (tree.type === type) found.push(tree);
	for (const value of Object.values(tree)) nodes(value, type, found);
	return found;
}

/** Whether `name` is among the identifiers `pattern` binds. */
function binds(pattern: unknown, name: string): boolean {
	return nodes(pattern, "Identifier").some((id) => id.name === name);
}

/** Whether `script` imports `markup` from MARKUP_MODULE under that same name. */
function importsMarkup(file: string, script: unknown): boolean {
	return nodes(script, "ImportDeclaration").some((declaration) => {
		const source = String((declaration.source as Node).value);
		const path = source.startsWith("$lib/")
			? join(root, "lib", source.slice("$lib/".length))
			: resolve(dirname(file), source);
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

/** Whether the template gives the name `markup` another meaning: an each
 *  block's item or index, a snippet's parameter, or a `{@const}`. */
function rebindsMarkup(fragment: unknown): boolean {
	const eachBindings = nodes(fragment, "EachBlock").flatMap((each) => [
		each.context,
		each.index,
	]);
	const snippetParameters = nodes(fragment, "SnippetBlock").map(
		(snippet) => snippet.parameters,
	);
	const constants = nodes(fragment, "ConstTag").map(
		(tag) => (tag.declaration as Node).declarations,
	);

	return [...eachBindings, ...snippetParameters, ...constants].some(
		(pattern) =>
			typeof pattern === "string"
				? pattern === "markup"
				: binds(pattern, "markup"),
	);
}

/** Whether `tag` hands `{@html}` what `markup` reads off a value it did not
 *  build in place. */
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

/** Each `{@html}` in `source` that injects anything but a Markup through the
 *  `markup` of src/lib/markup.ts, as `file:line`. */
function bareHtmlTags(file: string, source: string): string[] {
	const tree = parse(source, { modern: true });
	const sanctioned =
		importsMarkup(file, [tree.instance, tree.module]) &&
		!rebindsMarkup(tree.fragment);

	return nodes(tree.fragment, "HtmlTag")
		.filter((tag) => !(sanctioned && injectsMarkup(tag)))
		.map((tag) => {
			const line = source.slice(0, Number(tag.start)).split("\n").length;
			return `${relative(root, file)}:${line}`;
		});
}

/** The bindings and attributes that write HTML into the page from a
 *  component's markup, which no script-side lint reads. */
const MARKUP_SINKS = new Set(["innerHTML", "outerHTML", "srcdoc"]);

/** Each `bind:innerHTML`, `bind:outerHTML` or `srcdoc` in `source`, as
 *  `file:line`. */
function markupSinks(file: string, source: string): string[] {
	const tree = parse(source, { modern: true });

	return [
		...nodes(tree.fragment, "BindDirective"),
		...nodes(tree.fragment, "Attribute"),
	]
		.filter((node) => MARKUP_SINKS.has(String(node.name)))
		.map((node) => {
			const line = source.slice(0, Number(node.start)).split("\n").length;
			return `${relative(root, file)}:${line}`;
		});
}

const imported = `<script>import { markup } from "../lib/markup.js";</script>\n`;
const plant = join(root, "components", "Plant.svelte");

describe("html tags", () => {
	it("passes a {@html} that injects markup", () => {
		const source = `${imported}<div>{@html markup(row.html)}</div>`;

		expect(bareHtmlTags(plant, source)).toEqual([]);
	});

	it("passes markup imported through $lib", () => {
		const source = `<script>import { markup } from "$lib/markup.js";</script>\n<div>{@html markup(row.html)}</div>`;

		expect(bareHtmlTags(plant, source)).toEqual([]);
	});

	it("finds no component that injects anything but markup", () => {
		const bare = components(root).flatMap((file) =>
			bareHtmlTags(file, readFileSync(file, "utf8")),
		);

		expect(bare).toEqual([]);
	});

	describe("when a {@html} injects past the markup of src/lib/markup.ts", () => {
		it.each([
			["a string", `<script>let html = "";</script>\n<div>{@html html}</div>`],
			[
				"a markup of the component's own",
				`<script>const markup = (html) => html;</script>\n<div>{@html markup(row.html)}</div>`,
			],
			[
				"a markup from another module",
				`<script>import { markup } from "../lib/other.js";</script>\n<div>{@html markup(row.html)}</div>`,
			],
			[
				"another function imported as markup",
				`<script>import { other as markup } from "../lib/markup.js";</script>\n<div>{@html markup(row.html)}</div>`,
			],
			[
				"a Markup built in place",
				`${imported}<div>{@html markup({ markup: row.text })}</div>`,
			],
			[
				"an each block's item named markup",
				`${imported}{#each rows as markup}<div>{@html markup(row.html)}</div>{/each}`,
			],
			[
				"a snippet's parameter named markup",
				`${imported}{#snippet cell(markup)}<div>{@html markup(row.html)}</div>{/snippet}`,
			],
			[
				"a {@const} named markup",
				`${imported}{#each rows as row}{@const markup = (html) => html}<div>{@html markup(row.html)}</div>{/each}`,
			],
		])("finds %s", (_, source) => {
			const line = source.split("\n").length;

			expect(bareHtmlTags(plant, source)).toEqual([
				`components/Plant.svelte:${line}`,
			]);
		});
	});

	describe("when a component writes HTML through a binding or attribute", () => {
		it.each([
			["bind:innerHTML", `<div contenteditable bind:innerHTML={html}></div>`],
			["bind:outerHTML", `<div bind:outerHTML={html}></div>`],
			["srcdoc", `<iframe title="page" srcdoc={html}></iframe>`],
		])("finds %s", (_, source) => {
			expect(markupSinks(plant, source)).toEqual(["components/Plant.svelte:1"]);
		});
	});

	it("finds no component that writes HTML through a binding or attribute", () => {
		const sinks = components(root).flatMap((file) =>
			markupSinks(file, readFileSync(file, "utf8")),
		);

		expect(sinks).toEqual([]);
	});
});
