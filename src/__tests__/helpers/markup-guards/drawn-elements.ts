import { type AST, parse } from "svelte/compiler";
import { type Scope, scope, texts, words } from "./class-strings.js";
import { elementsIn, lineOf } from "./markup-tree.js";

export function drawnElements(source: string): DrawnElement[] {
	const ast = parse(source, { modern: true });
	const bindings = scope(ast.module, ast.instance);

	return elementsIn(ast.fragment).map(
		(node) => new DrawnElement({ node, bindings, source }),
	);
}

export function drawnClasses(source: string): string[] {
	return drawnElements(source).flatMap((element) => element.classes);
}

export class DrawnElement {
	private readonly node: AST.ElementLike;
	private readonly bindings: Scope;
	private readonly source: string;

	constructor(props: {
		readonly node: AST.ElementLike;
		readonly bindings: Scope;
		readonly source: string;
	}) {
		this.node = props.node;
		this.bindings = props.bindings;
		this.source = props.source;
	}

	get name(): string {
		return this.node.name;
	}

	get classes(): string[] {
		return [...this.classWords, ...this.classDirectives];
	}

	get classWords(): string[] {
		return this.attributes("class").flatMap(({ value }) =>
			words(value, this.bindings),
		);
	}

	get classDirectives(): string[] {
		return this.node.attributes
			.filter((attribute) => attribute.type === "ClassDirective")
			.map(({ name }) => name);
	}

	get styleDirectives(): AST.StyleDirective[] {
		return this.node.attributes.filter(
			(attribute) => attribute.type === "StyleDirective",
		);
	}

	get names(): string[] {
		return this.node.attributes.flatMap((attribute) =>
			"name" in attribute ? [attribute.name] : [],
		);
	}

	has(attribute: string): boolean {
		return this.attributes(attribute).length > 0;
	}

	texts(attribute: string): string[] {
		return this.attributes(attribute).flatMap(({ value }) =>
			texts(value, this.bindings),
		);
	}

	/** The code `attribute` is given, when that is one expression and no other text. */
	expression(attribute: string): string | undefined {
		const value = this.attributes(attribute).at(0)?.value;
		if (value === undefined || value === true || Array.isArray(value)) {
			return undefined;
		}

		return this.codeOf(value);
	}

	/** The code of each expression the element itself writes out as text. */
	get writtenExpressions(): string[] {
		return this.node.fragment.nodes
			.filter((node) => node.type === "ExpressionTag")
			.map((tag) => this.codeOf(tag));
	}

	offence(...found: readonly string[]): string {
		return [
			`<${this.name}>`,
			...found,
			`at line ${lineOf(this.source, this.node)}`,
		].join(" ");
	}

	private codeOf(tag: AST.ExpressionTag): string {
		return this.source.slice(tag.start, tag.end);
	}

	private attributes(name: string): AST.Attribute[] {
		return this.node.attributes
			.filter((attribute) => attribute.type === "Attribute")
			.filter((attribute) => attribute.name === name);
	}
}
