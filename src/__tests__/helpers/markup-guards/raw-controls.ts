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

/** What makes one element a control, as the tag would be written: a `role` or
 *  a `this` that can be a control's, or that the scope cannot enumerate. */
function controlMarks(element: AST.ElementLike, bindings: Scope): string[] {
	const marks: string[] = [];
	if (element.type === "RegularElement" && RAW_TAGS.includes(element.name)) {
		marks.push(`<${element.name}>`);
	}

	if (element.type === "RegularElement" && element.name === "input") {
		const mark = inputMark(element, bindings);
		if (mark) marks.push(mark);
	}

	if (element.type === "SvelteElement") {
		const tags = literals(element.tag, bindings) ?? [OPAQUE];
		if (tags.some((tag) => tag.includes(OPAQUE))) {
			marks.push(`<svelte:element this=${UNREAD}>`);
		}
		for (const tag of RAW_TAGS) {
			if (tags.includes(tag)) marks.push(`<svelte:element this="${tag}">`);
		}
		if (tags.includes("input") && inputMark(element, bindings)) {
			marks.push('<svelte:element this="input">');
		}
	}

	for (const attribute of element.attributes) {
		if (attribute.type !== "Attribute" || attribute.name !== "role") continue;
		for (const role of words(attribute.value, bindings)) {
			if (role.includes(OPAQUE)) {
				marks.push(`<${element.name} role=${UNREAD}>`);
			} else if (CONTROL_ROLES.includes(role)) {
				marks.push(`<${element.name} role="${role}">`);
			}
		}
	}

	return marks;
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
