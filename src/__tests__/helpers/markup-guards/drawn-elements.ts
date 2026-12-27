import { type AST, parse } from "svelte/compiler";
import { type Scope, scope, texts, words } from "./class-strings.js";
import { elementsIn, lineOf } from "./markup-tree.js";

export function drawnElements(source: string): DrawnElement[] {
	const ast = parse(source, { modern: true });
	const bindings = scope(ast.module, ast.instance);

	return elementsIn(ast.fragment).map(
		(node) => new DrawnElement({ node, bindings, line: lineOf(source, node) }),
	);
}

export function drawnClasses(source: string): string[] {
	return drawnElements(source).flatMap((element) => element.classes);
}

export class DrawnElement {
	private readonly node: AST.ElementLike;
	private readonly bindings: Scope;
	private readonly line: number;

	constructor(props: {
		readonly node: AST.ElementLike;
		readonly bindings: Scope;
		readonly line: number;
	}) {
		this.node = props.node;
		this.bindings = props.bindings;
		this.line = props.line;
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

	offence(...found: readonly string[]): string {
		return [`<${this.name}>`, ...found, `at line ${this.line}`].join(" ");
	}

	private attributes(name: string): AST.Attribute[] {
		return this.node.attributes
			.filter((attribute) => attribute.type === "Attribute")
			.filter((attribute) => attribute.name === name);
	}
}
