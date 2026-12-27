import { type AST, parse } from "svelte/compiler";
import { lineAt } from "../../../../scripts/source-text.js";
import { OPAQUE, UNREAD } from "./class-strings.js";
import { descendants, type Node } from "./markup-tree.js";

export interface Wording {
	readonly text: string;
	readonly start: number;
}

const SCRIPT = '<script lang="ts">';

/** A script is read as a component that draws nothing, so one parser serves both. */
export class WordedSource {
	readonly ast: AST.Root;
	readonly #source: string;
	readonly #opening: number;

	constructor(path: string, { source }: { readonly source: string }) {
		const drawn = path.endsWith(".svelte");
		this.ast = parse(drawn ? source : `${SCRIPT}${source}\n</script>`, {
			modern: true,
		});
		this.#source = source;
		this.#opening = drawn ? 0 : SCRIPT.length;
	}

	/** Each wording once, in the order the file has them. */
	quoted(wordings: readonly Wording[]): string[] {
		const quotes = wordings
			.toSorted((a, b) => a.start - b.start)
			.map(({ text, start }) => {
				const words = text.trim().replaceAll(OPAQUE, UNREAD);
				return `"${words}" at line ${lineAt(this.#source, start - this.#opening)}`;
			});

		return Array.from(new Set(quotes));
	}
}

export function wordingsIn(tree: unknown): Wording[] {
	return ["Text", "Literal", "TemplateLiteral"]
		.flatMap((type) => descendants(tree, type))
		.flatMap(wordingOf);
}

/** What a text, a string or a template says. A hole in a template reads as a
 *  word of its own, since what fills it is not the writer's to word. */
export function wordingOf(node: Node): Wording[] {
	const start = Number(node.start);
	if (node.type === "TemplateLiteral") {
		return [{ text: joined(node), start }];
	}

	if (node.type === "Text") {
		const text = String(node.data);
		return [{ text, start: start + text.length - text.trimStart().length }];
	}

	return typeof node.value === "string" ? [{ text: node.value, start }] : [];
}

function joined({ quasis }: Node): string {
	return descendants(quasis, "TemplateElement")
		.map(({ value }) => (hasCooked(value) ? value.cooked : ""))
		.join(OPAQUE);
}

function hasCooked(value: unknown): value is { readonly cooked: string } {
	return typeof value === "object" && value !== null && "cooked" in value;
}
