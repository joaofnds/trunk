import { type AST, parse } from "svelte/compiler";
import { descendants, isNode, lineOf, type Node } from "./markup-tree.js";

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

const HELD = new Set(["Button", "RowAction", "CancelConfirm"]);
const WORK =
	/^(?:busy|running|saving|submitting|committing|pending|loading|underway|held|isHeld|isRunning)$/;

/** The controls that read work under way as `disabled`, which greys them at
 *  once, so work that ends within a few frames flashes them. */
export function greyedByWork(source: string): string[] {
	const ast = parse(source, { modern: true });

	return descendants(ast.fragment, "Component")
		.map((node) => node as Node & AST.Component)
		.filter(({ name }) => HELD.has(name))
		.filter(({ attributes }) =>
			disabledValues(attributes)
				.flatMap((value) => descendants(value, "Identifier"))
				.some(({ name }) => WORK.test(String(name))),
		)
		.map((control) => `${control.name} at line ${lineOf(source, control)}`);
}

function disabledValues(attributes: AST.Component["attributes"]): unknown[] {
	const given = attributes
		.filter((attribute) => attribute.type === "Attribute")
		.filter(({ name }) => name === "disabled");
	const passed = descendants(attributes, "Property").filter(
		({ key }) => isNode(key) && key.name === "disabled",
	);

	return [...given, ...passed].map(({ value }) => value);
}

const KEYFRAMES = /@keyframes\s+([\w-]+)\s*\{((?:[^{}]|\{[^{}]*\})*)\}/g;
const TURNS = /\brotate\b/;

export function spinningKeyframes(css: string): string[] {
	return Array.from(css.matchAll(KEYFRAMES))
		.filter(([, , body]) => TURNS.test(body))
		.map(([, name]) => name);
}
