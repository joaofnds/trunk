import { parse } from "svelte/compiler";
import { lineAt } from "../../../../scripts/source-text.js";
import { descendants, isElement } from "./markup-tree.js";

const OFFER = /^Show (?:less|fewer|(?:\S+ )?more)\b/;

const WORDING = ["Text", "Literal", "TemplateElement"];

interface Wording {
	readonly text: string;
	readonly start: number;
}

export function handDrawnShowMore(source: string): string[] {
	const ast = parse(source, { modern: true });
	const handedOver = new Set(
		descendants(ast.fragment, "Component")
			.filter(isElement)
			.filter(({ name }) => name === "ShowMore")
			.flatMap(({ attributes }) => wordingsIn(attributes, source))
			.map(({ start }) => start),
	);

	return wordingsIn([ast.module, ast.instance, ast.fragment], source)
		.filter(({ text, start }) => OFFER.test(text) && !handedOver.has(start))
		.map(({ text, start }) => `"${text}" at line ${lineAt(source, start)}`);
}

function wordingsIn(tree: unknown, source: string): Wording[] {
	return WORDING.flatMap((type) => descendants(tree, type))
		.map((node) => ({ start: Number(node.start), end: Number(node.end) }))
		.map(({ start, end }) => ({
			text: unquoted(source.slice(start, end)),
			start,
		}))
		.sort((a, b) => a.start - b.start);
}

const unquoted = (text: string) => text.replace(/^["'\s]+|["'\s]+$/g, "");
