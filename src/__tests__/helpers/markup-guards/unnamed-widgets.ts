import { type AST, parse } from "svelte/compiler";
import { scope, texts } from "./class-strings.js";
import { elementsIn, lineOf } from "./markup-tree.js";

/** The roles ARIA requires a name on and takes none from the element's content. */
const NAMED_BY_AUTHOR = new Set([
	"alertdialog",
	"combobox",
	"dialog",
	"grid",
	"img",
	"listbox",
	"menu",
	"progressbar",
	"radiogroup",
	"slider",
	"tablist",
	"tree",
]);
const NAMES = new Set(["aria-label", "aria-labelledby"]);

export function unnamedWidgets(source: string): string[] {
	const ast = parse(source, { modern: true });
	const bindings = scope(ast.module, ast.instance);
	const needsName = ({ attributes }: AST.ElementLike) =>
		attributes.some(
			(attribute) =>
				attribute.type === "Attribute" &&
				attribute.name === "role" &&
				texts(attribute.value, bindings).some((role) =>
					NAMED_BY_AUTHOR.has(role),
				),
		);
	const mayTakeName = ({ attributes }: AST.ElementLike) =>
		attributes.some(
			(attribute) =>
				attribute.type === "SpreadAttribute" ||
				(attribute.type === "Attribute" && NAMES.has(attribute.name)),
		);

	return elementsIn(ast.fragment)
		.filter((element) => needsName(element) && !mayTakeName(element))
		.map((element) => `<${element.name}> at line ${lineOf(source, element)}`);
}
