import { descendants, isElement } from "./markup-tree.js";
import { WordedSource, wordingsIn } from "./wordings.js";

const OFFER = /^\s*Show (?:less|fewer|(?:\S+ )?more)\b/;

export function handDrawnShowMore(source: string): string[] {
	const file = new WordedSource("Component.svelte", { source });
	const handedOver = new Set(
		descendants(file.ast.fragment, "Component")
			.filter(isElement)
			.filter(({ name }) => name === "ShowMore")
			.flatMap(({ attributes }) => wordingsIn(attributes))
			.map(({ start }) => start),
	);

	return file.quoted(
		wordingsIn(file.ast).filter(
			({ text, start }) => OFFER.test(text) && !handedOver.has(start),
		),
	);
}
