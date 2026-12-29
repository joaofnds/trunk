import type { AST } from "svelte/compiler";
import { OPAQUE } from "./class-strings.js";
import { descendants, elementsIn, isNode, type Node } from "./markup-tree.js";
import {
	WordedSource,
	type Wording,
	wordingOf,
	wordingsIn,
} from "./wordings.js";

/** The words title case leaves small between the first and the last. */
const SMALL = new Set(
	"a an and as at but by for from if in into nor of on onto or than the to via with".split(
		" ",
	),
);

/** The names under which a caller hands a button in another file its words. */
const HANDED_OVER = new Set([
	"backLabel",
	"confirmLabel",
	"okLabel",
	"submitLabel",
]);

/** What stands beside a menu entry's `text`, a button's `label` and a dialog's
 *  `title`. */
const ACTED_ON = new Map([
	["text", ["action", "checked", "groups"]],
	["label", ["onclick", "run", "runs", "variant"]],
	["title", ["confirmLabel", "done", "message", "okLabel", "placeholder"]],
]);

const OPENS_A_DIALOG = /(?:Dialog|Palette)$/;

const TOOLTIPS = new Set(["tooltip", "data-tooltip"]);

/** The words with a capital of their own, the two sides of a merge and its output
 *  among them. */
const NAMES = new Set(["Current", "Git", "Incoming", "Output", "Trunk"]);

const COMPARISONS = new Set(["===", "!==", "<", ">", "<=", ">="]);

/** Every button, menu entry and dialog title whose words are not in title case.
 *  A word the code works out, such as the name of a branch, is taken as it comes. */
export function sentenceCasedLabels(
	path: string,
	{ source }: { readonly source: string },
): string[] {
	const file = new WordedSource(path, { source });
	const reading = new Reading(file.ast);
	const said = [
		...drawnByButtons(file.ast),
		...titlesOfDialogs(file.ast),
		...handedOver(file.ast),
		...actedOn(file.ast),
	].flatMap((words) => reading.wordsIn(words));

	return file.quoted(said.filter(({ text }) => !isTitle(text)));
}

/** Every tooltip that capitalizes a word inside a sentence. */
export function titleCasedTooltips(source: string): string[] {
	const file = new WordedSource("Component.svelte", { source });
	const reading = new Reading(file.ast);
	const said = descendants(file.ast.fragment, "Attribute")
		.filter(({ name }) => TOOLTIPS.has(String(name)))
		.flatMap(({ value }) => reading.wordsIn(value));

	return file.quoted(said.filter(({ text }) => !isSentence(text)));
}

function isSentence(text: string): boolean {
	const inside = text.matchAll(/(?<=[\p{L}\p{N},;)] )\p{Lu}\p{Ll}+/gu);

	return Array.from(inside).every(({ 0: word }) => NAMES.has(word));
}

/** A small word at either end is right in both cases, since a label can be built
 *  from pieces and only the whole says which of its words is the first. */
function isTitle(text: string): boolean {
	const words = text.split(/\s+/).filter(Boolean);

	return words.every((word, at) => {
		const letters = word.replace(/^[^\p{L}]+|[^\p{L}]+$/gu, "");
		if (letters === "" || word.includes(OPAQUE)) return true;

		const capital = /^\p{Lu}/u.test(letters);
		if (!SMALL.has(letters.toLowerCase())) return capital;

		return !capital || at === 0 || at === words.length - 1;
	});
}

function drawnByButtons(ast: AST.Root): unknown[] {
	return descendants(ast.fragment, "Component")
		.filter(({ name }) => name === "Button")
		.map(({ fragment }) => fragment);
}

function titlesOfDialogs(ast: AST.Root): unknown[] {
	return elementsIn(ast.fragment).flatMap(({ name, attributes }) => {
		const given = new Map(
			attributes
				.filter((attribute) => attribute.type === "Attribute")
				.map((attribute) => [attribute.name, attribute.value]),
		);
		if (OPENS_A_DIALOG.test(name)) return [given.get("title")];

		const [role] = wordingsIn(given.get("role"));

		return role?.text === "dialog" ? [given.get("aria-label")] : [];
	});
}

function handedOver(ast: AST.Root): unknown[] {
	const attributes = descendants(ast.fragment, "Attribute").filter(({ name }) =>
		HANDED_OVER.has(String(name)),
	);
	const properties = descendants(ast, "Property").filter((property) =>
		HANDED_OVER.has(keyOf(property)),
	);

	return [...attributes, ...properties].map(({ value }) => value);
}

function actedOn(ast: AST.Root): unknown[] {
	return descendants(ast, "ObjectExpression")
		.flatMap((object) => labelsAmong(propertiesOf(object)))
		.map(({ value }) => value);
}

function labelsAmong(properties: readonly Node[]): Node[] {
	const keys = properties.map(keyOf);

	return properties.filter((property) =>
		ACTED_ON.get(keyOf(property))?.some((key) => keys.includes(key)),
	);
}

/** The words a tree says, followed into the constants and snippets of its own
 *  file. What only decides which words show is not said. */
class Reading {
	readonly #constants: ReadonlyMap<string, unknown>;
	readonly #snippets: ReadonlyMap<string, unknown>;

	constructor(ast: AST.Root) {
		this.#constants = new Map(
			descendants([ast.module, ast.instance], "VariableDeclarator").map(
				({ id, init }) => [nameOf(id), init],
			),
		);
		this.#snippets = new Map(
			descendants(ast.fragment, "SnippetBlock").map(({ expression, body }) => [
				nameOf(expression),
				body,
			]),
		);
	}

	wordsIn(tree: unknown, seen: ReadonlySet<string> = new Set()): Wording[] {
		if (Array.isArray(tree)) {
			return tree.flatMap((child) => this.wordsIn(child, seen));
		}

		if (!isNode(tree)) return [];

		switch (tree.type) {
			case "Text":
			case "Literal":
				return wordingOf(tree);
			case "TemplateLiteral":
				return [...wordingOf(tree), ...this.wordsIn(tree.expressions, seen)];
			case "Identifier":
				return this.#following(this.#constants, nameOf(tree), seen);
			case "RenderTag":
				return descendants(tree.expression, "Identifier").flatMap((called) =>
					this.#following(this.#snippets, nameOf(called), seen),
				);
			case "MemberExpression":
				return this.wordsIn(tree.object, seen);
			case "ObjectExpression":
				return this.wordsIn(saidBy(tree), seen);
			case "BinaryExpression":
				return COMPARISONS.has(String(tree.operator))
					? []
					: this.wordsIn([tree.left, tree.right], seen);
			default:
				return this.#insideOf(tree, seen);
		}
	}

	#following(
		held: ReadonlyMap<string, unknown>,
		name: string,
		seen: ReadonlySet<string>,
	): Wording[] {
		return seen.has(name)
			? []
			: this.wordsIn(held.get(name), new Set([...seen, name]));
	}

	#insideOf(node: Node, seen: ReadonlySet<string>): Wording[] {
		const { attributes, callee, params, test, ...said } = node;

		return this.wordsIn(Object.values(said), seen);
	}
}

function propertiesOf({ properties }: Node): Node[] {
	return Array.isArray(properties)
		? properties.filter(isNode).filter(({ type }) => type === "Property")
		: [];
}

function saidBy(object: Node): unknown[] {
	const properties = propertiesOf(object);
	const labels = labelsAmong(properties);

	return (labels.length > 0 ? labels : properties).map(({ value }) => value);
}

function keyOf({ key }: Node): string {
	return nameOf(key);
}

function nameOf(node: unknown): string {
	return isNode(node) ? String(node.name ?? node.value) : "";
}
