import { type AST, parse } from "svelte/compiler";
import { descendants, lineOf, type Node } from "./markup-tree.js";

const UNDER_WAY = /\b[A-Z][a-z]*ing(?:\.\.\.|…)/;

export function underWayLabels(source: string): string[] {
	const ast = parse(source, { modern: true });

	return descendants(ast.fragment, "Component")
		.map((node) => node as Node & AST.Component)
		.filter((button) => button.name === "Button")
		.filter((button) =>
			button.fragment.nodes.some((child) =>
				UNDER_WAY.test(source.slice(child.start, child.end)),
			),
		)
		.map((button) => `Button at line ${lineOf(source, button)}`);
}

const KEYFRAMES = /@keyframes\s+([\w-]+)\s*\{((?:[^{}]|\{[^{}]*\})*)\}/g;
const TURNS = /\brotate\b/;

export function spinningKeyframes(css: string): string[] {
	return Array.from(css.matchAll(KEYFRAMES))
		.filter(([, , body]) => TURNS.test(body))
		.map(([, name]) => name);
}
