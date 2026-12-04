import { readdirSync, readFileSync } from "node:fs";
import { join, relative, resolve } from "node:path";
import { parse } from "svelte/compiler";
import { describe, expect, it } from "vitest";

const root = resolve(process.cwd(), "src");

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

function htmlTags(tree: unknown, found: Node[] = []): Node[] {
	if (Array.isArray(tree)) {
		for (const child of tree) htmlTags(child, found);
		return found;
	}
	if (!isNode(tree)) return found;

	if (tree.type === "HtmlTag") found.push(tree);
	for (const value of Object.values(tree)) htmlTags(value, found);
	return found;
}

/** Whether `tag` injects what `markup` reads off a Markup, the one shape a
 *  reply from another machine has cleaned again on its arrival here. */
function injectsMarkup(tag: Node): boolean {
	const expression = tag.expression as Node;
	if (expression.type !== "CallExpression") return false;

	const callee = expression.callee as Node & { name?: string };
	return callee.type === "Identifier" && callee.name === "markup";
}

/** Each `{@html}` in `source` that injects anything else, as `file:line`. */
function bareHtmlTags(file: string, source: string): string[] {
	const tree = parse(source, { modern: true });

	return htmlTags(tree.fragment)
		.filter((tag) => !injectsMarkup(tag))
		.map((tag) => {
			const line = source.slice(0, Number(tag.start)).split("\n").length;
			return `${relative(root, file)}:${line}`;
		});
}

describe("html tags", () => {
	it("finds a {@html} that injects a string", () => {
		const source = `<script>let html = "";</script>\n<div>{@html html}</div>`;

		expect(bareHtmlTags(join(root, "Plant.svelte"), source)).toEqual([
			"Plant.svelte:2",
		]);
	});

	it("passes a {@html} that injects markup", () => {
		const source = `<div>{@html markup(row.html)}</div>`;

		expect(bareHtmlTags(join(root, "Plant.svelte"), source)).toEqual([]);
	});

	it("finds no component that injects anything but markup", () => {
		const bare = components(root).flatMap((file) =>
			bareHtmlTags(file, readFileSync(file, "utf8")),
		);

		expect(bare).toEqual([]);
	});
});
