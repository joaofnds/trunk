import { type AST, parse } from "svelte/compiler";
import { descendants, lineOf, type Node } from "./markup-tree.js";

export function handPlacedCancels(source: string): string[] {
	const ast = parse(source, { modern: true });
	const rows = descendants(ast.fragment, "Fragment")
		.map((node) => buttonsIn(node as Node & AST.Fragment))
		.filter((buttons) => buttons.length > 1);
	const placed = new Set(
		rows.flat().filter((button) => wordsOf(button, source) === "Cancel"),
	);

	return Array.from(placed).map(
		(button) => `Cancel at line ${lineOf(source, button)}`,
	);
}

/** The buttons a fragment draws side by side, those an `{#if}` holds included. */
function buttonsIn(fragment: AST.Fragment): AST.Component[] {
	return fragment.nodes.flatMap((node) => {
		if (node.type === "IfBlock") {
			return [node.consequent, node.alternate]
				.filter((branch) => branch !== null)
				.flatMap(buttonsIn);
		}

		return node.type === "Component" && node.name === "Button" ? [node] : [];
	});
}

function wordsOf(button: AST.Component, source: string): string {
	return button.fragment.nodes
		.map(({ start, end }) => source.slice(start, end))
		.join("")
		.trim();
}
