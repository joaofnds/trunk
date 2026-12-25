import { readFileSync } from "node:fs";

const RULE = /([^{}]+)\{([^{}]*)\}/g;
const COMMENT = /\/\*[\s\S]*?\*\//g;
const BEFORE_STYLE = /^[\s\S]*<style[^>]*>/;

/** What a selector sets, over every rule that names it. */
interface Rule {
	valueOf(property: string): string;
}

/** The rules of a stylesheet, or of the `<style>` of a component. */
export class Stylesheet {
	private readonly css: string;

	constructor(source: string) {
		this.css = withoutComments(source.replace(BEFORE_STYLE, ""));
	}

	static read(path: string): Stylesheet {
		return new Stylesheet(readFileSync(path, "utf8"));
	}

	rule(selector: string): Rule {
		const declarations = Array.from(this.css.matchAll(RULE))
			.filter(([, selectors]) => listed(selectors).includes(selector))
			.flatMap(([, , body]) => body.split(";"))
			.map((declaration) => declaration.trim().split(/:\s+/));

		return {
			valueOf(property) {
				const value = declarations.findLast(([name]) => name === property)?.[1];
				if (value === undefined) {
					throw new Error(`${selector} sets no ${property}`);
				}

				return value.replace(/\s+/g, " ");
			},
		};
	}
}

export function withoutComments(css: string): string {
	return css.replace(COMMENT, "");
}

/** The entries of a CSS list, whose commas inside parentheses split nothing. */
export function listed(list: string): string[] {
	const entries = [""];
	let depth = 0;
	for (const character of list) {
		if (character === "(") depth++;
		if (character === ")") depth--;

		if (character === "," && depth === 0) entries.push("");
		else entries[entries.length - 1] += character;
	}

	return entries.map((entry) => entry.trim());
}
