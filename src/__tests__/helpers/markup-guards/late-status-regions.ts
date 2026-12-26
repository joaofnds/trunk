import { type AST, parse } from "svelte/compiler";
import { descendants, elementsIn, lineOf } from "./markup-tree.js";

/** The primitives that keep their status region mounted while they are given nothing to say. */
const KEEP_REGION = ["StatusLine", "ListMessage"];
const CONDITIONAL = ["IfBlock", "EachBlock", "AwaitBlock", "KeyBlock"];

const staticText = (value: AST.Attribute["value"]) =>
	Array.isArray(value) && value[0]?.type === "Text" ? value[0].data : undefined;

const isLiveRegion = ({ attributes }: AST.ElementLike) =>
	attributes.some(
		(attribute) =>
			attribute.type === "Attribute" &&
			(attribute.name === "aria-live" ||
				(attribute.name === "role" &&
					staticText(attribute.value) === "status")),
	);

const hasFixedWords = ({ fragment }: AST.ElementLike) =>
	fragment.nodes.some(
		(node) =>
			node.type !== "SnippetBlock" &&
			node.type !== "Comment" &&
			!(node.type === "Text" && node.data.trim() === ""),
	);

const arrivesSpeaking = (element: AST.ElementLike) =>
	KEEP_REGION.includes(element.name)
		? hasFixedWords(element)
		: isLiveRegion(element);

export function lateStatusRegions(source: string): string[] {
	const ast = parse(source, { modern: true });
	const conditional = CONDITIONAL.flatMap((type) =>
		descendants(ast.fragment, type),
	);
	const arriving = new Set(
		elementsIn(ast.fragment).filter(
			(element) =>
				arrivesSpeaking(element) &&
				conditional.some(
					(block) =>
						Number(block.start) < element.start &&
						element.end < Number(block.end),
				),
		),
	);

	return Array.from(arriving).map(
		(element) => `<${element.name}> at line ${lineOf(source, element)}`,
	);
}
