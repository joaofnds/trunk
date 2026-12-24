import { type AST, parse } from "svelte/compiler";
import { descendants, lineOf, type Node } from "./markup-tree.js";

/** A label that says its work is under way, as "Committing..." or "Pulling…". */
const UNDER_WAY = /\b[A-Z][a-z]*ing(?:\.\.\.|…)/;

/** Every `Button` whose label says its work is under way, each with its line.
 *  A button holds its running work with `busy`, which keeps its own label,
 *  color and focus and turns the spinner, where a swapped label is the sign of
 *  a button disabled while it works. */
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

/** The keyframes a stylesheet declares that turn something. Work under way
 *  turns the app's one spinner, `animate-spin` from `src/app.css`, so a second
 *  spin is a second look for the same state. */
export function spinningKeyframes(css: string): string[] {
	return Array.from(css.matchAll(KEYFRAMES))
		.filter(([, , body]) => TURNS.test(body))
		.map(([, name]) => name);
}
