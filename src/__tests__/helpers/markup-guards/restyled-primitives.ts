import { type AST, parse, parseCss } from "svelte/compiler";
import { descendants, type Node } from "./markup-tree.js";
import { lineAt } from "./source-text.js";

/** What a primitive draws on its own element: its type, its colors, its fill,
 *  its frame and its ring. Placing, sizing and insetting the element stays
 *  with the caller. */
const LOOK = new Set([
	"color",
	"caret-color",
	"-webkit-text-fill-color",
	"accent-color",
	"font",
	"font-family",
	"font-size",
	"font-weight",
	"font-style",
	"line-height",
	"letter-spacing",
	"text-decoration",
	"text-transform",
	"background",
	"background-color",
	"box-shadow",
	"outline",
	"outline-color",
	"outline-style",
	"outline-width",
	"outline-offset",
	"border-color",
	"border-radius",
	"opacity",
]);
/** The elements only a primitive draws, since a raw one fails `rawControls`. */
const PRIMITIVE_ELEMENT =
	/(?:^|[\s>+~,(])(?:textarea|input|button|dialog)(?![\w-])/;
const GLOBAL = /:global\(((?:[^()]|\([^()]*\))*)\)/g;
/** A `:has()` picks the rule's subject and styles nothing inside it. */
const HAS = /:has\((?:[^()]|\([^()]*\))*\)/g;
/** A `:not()` names what the rule leaves alone. */
const NOT = /:not\((?:[^()]|\([^()]*\))*\)/g;
/** A part of the element the primitive draws whole. */
const DRAWN_PART = /::(?:placeholder|selection)/;

const isRule = (node: Node): node is Node & AST.CSS.Rule =>
	node.type === "Rule";

/** What `rule` sets of a primitive's look, when `reaches` finds a primitive's
 *  element in the element it styles. */
function restyles(
	source: string,
	rule: AST.CSS.Rule,
	reaches: (subject: string) => boolean,
): string[] {
	const selector = source
		.slice(rule.prelude.start, rule.prelude.end)
		.replace(/\s+/g, " ");
	const subject = selector.replace(HAS, "").replace(NOT, "");
	if (!reaches(subject)) return [];

	const line = lineAt(source, rule.start);
	const whole = DRAWN_PART.test(subject);
	return rule.block.children
		.filter((child) => child.type === "Declaration")
		.filter((declaration) => whole || LOOK.has(declaration.property))
		.map(
			(declaration) =>
				`${selector} sets ${declaration.property} at line ${line}`,
		);
}

/** A `<style>` rule that sets how a primitive's own element looks, reached
 *  through `:global()`. The caller's rule is unlayered and beats the
 *  primitive's utilities, so the primitive's states stop showing: a busy field
 *  that keeps its strong text never greys (docs/design-system.md, Primitives). */
export function restyledPrimitives(source: string): string[] {
	const ast = parse(source, { modern: true });
	if (!ast.css) return [];

	return descendants(ast.css, "Rule")
		.filter(isRule)
		.flatMap((rule) =>
			restyles(source, rule, (subject) =>
				Array.from(subject.matchAll(GLOBAL)).some(([, inner]) =>
					PRIMITIVE_ELEMENT.test(inner),
				),
			),
		);
}

/** A global stylesheet's rule that sets how a primitive's element looks from
 *  outside a layer. Tailwind layers the primitive's utilities, and an unlayered
 *  rule beats every layered one, so a disabled field would keep its placeholder
 *  in the enabled color. Under `@layer base` the same rule is a default the
 *  utilities override. */
export function unlayeredRestyles(css: string): string[] {
	const found: string[] = [];
	const visit = (
		nodes: readonly (AST.CSS.Rule | AST.CSS.Atrule | AST.CSS.Declaration)[],
	) => {
		for (const node of nodes) {
			if (node.type === "Rule") {
				found.push(
					...restyles(css, node, (subject) => PRIMITIVE_ELEMENT.test(subject)),
				);
				visit(node.block.children);
			} else if (
				node.type === "Atrule" &&
				node.name !== "layer" &&
				node.block
			) {
				visit(node.block.children);
			}
		}
	};

	visit(parseCss(css).children);
	return found;
}
