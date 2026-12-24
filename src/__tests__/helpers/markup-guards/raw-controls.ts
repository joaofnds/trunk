import { type AST, parse } from "svelte/compiler";
import {
	literals,
	OPAQUE,
	type Scope,
	scope,
	UNREAD,
	words,
} from "./class-strings.js";
import { descendants, isElement, lineOf } from "./markup-tree.js";

const CONTROL_ROLES = ["button", "tab"];
/** The one type an `<input>` may take outside the primitives, since it draws
 *  nothing. Every other type draws a field, a button, a box to check or a
 *  slider in the platform's own look, and a missing, empty or unknown type
 *  draws a text field. */
const UNGUARDED_TYPES = ["hidden"];
/** The elements that draw a control or a part of one in the platform's own
 *  look, each of which a primitive in `src/lib/ui` draws instead. */
const RAW_TAGS = [
	"button",
	"textarea",
	"summary",
	"progress",
	"details",
	"select",
];

/** An `<input>` that draws a field or a button: any type but the unguarded
 *  ones, in any case, or a type the scope cannot enumerate. */
function inputMark(element: AST.ElementLike, bindings: Scope): string | null {
	const type = element.attributes.find(
		(a): a is AST.Attribute => a.type === "Attribute" && a.name === "type",
	);
	if (!type) return "<input>";

	const types = type.value === true ? [""] : words(type.value, bindings);
	if (types.some((t) => t.includes(OPAQUE))) return `<input type=${UNREAD}>`;
	if (types.length === 0) return '<input type="">';

	const drawn = types.find((t) => !UNGUARDED_TYPES.includes(t.toLowerCase()));
	return drawn === undefined ? null : `<input type="${drawn}">`;
}

/** What makes one element a control, as the tag would be written: a tag, a
 *  `this` or a `role` that can be a control's, or that the scope cannot
 *  enumerate. */
function controlMarks(element: AST.ElementLike, bindings: Scope): string[] {
	return [...tagMarks(element, bindings), ...roleMarks(element, bindings)];
}

function tagMarks(element: AST.ElementLike, bindings: Scope): string[] {
	if (element.type === "SvelteElement") return thisMarks(element, bindings);
	if (element.type !== "RegularElement") return [];
	if (RAW_TAGS.includes(element.name)) return [`<${element.name}>`];
	if (element.name !== "input") return [];

	const mark = inputMark(element, bindings);
	return mark ? [mark] : [];
}

function thisMarks(element: AST.SvelteElement, bindings: Scope): string[] {
	const tags = literals(element.tag, bindings) ?? [OPAQUE];
	const drawn = RAW_TAGS.filter((tag) => tags.includes(tag));
	if (tags.some((tag) => tag.includes(OPAQUE))) drawn.unshift(UNREAD);
	if (tags.includes("input") && inputMark(element, bindings)) {
		drawn.push("input");
	}

	return drawn.map((tag) =>
		tag === UNREAD
			? `<svelte:element this=${UNREAD}>`
			: `<svelte:element this="${tag}">`,
	);
}

function roleMarks(element: AST.ElementLike, bindings: Scope): string[] {
	return element.attributes
		.flatMap((attribute) =>
			attribute.type === "Attribute" && attribute.name === "role"
				? words(attribute.value, bindings)
				: [],
		)
		.filter((role) => role.includes(OPAQUE) || CONTROL_ROLES.includes(role))
		.map((role) =>
			role.includes(OPAQUE)
				? `<${element.name} role=${UNREAD}>`
				: `<${element.name} role="${role}">`,
		);
}

/** A control written where a primitive should be: one of the raw tags, an
 *  `<input>` of any type but the unguarded ones, an element a
 *  `role` turns into a button or a tab, or a `<svelte:element>` that can render
 *  one of those. A `role` or a `this` the scope cannot enumerate counts, since
 *  it can be either. The primitive carries the frame, the sizes and the focus
 *  ring, and a control in scoped CSS passes every other guard while looking
 *  right (docs/design-system.md, Primitives). */
export function rawControls(source: string): string[] {
	const ast = parse(source, { modern: true });
	const bindings = scope(ast.module, ast.instance);
	const elements = descendants(ast.fragment, "RegularElement")
		.concat(descendants(ast.fragment, "SvelteElement"))
		.filter(isElement)
		.sort((a, b) => a.start - b.start);

	return elements.flatMap((element) => {
		const line = lineOf(source, element);

		return controlMarks(element, bindings).map(
			(mark) => `${mark} at line ${line}`,
		);
	});
}
