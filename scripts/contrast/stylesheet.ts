import { readFileSync } from "node:fs";
import { itemAt } from "../../src/lib/item-at.js";
import { cssOf } from "../frontend-sources.js";

const RULE = /([^{}]+)\{([^{}]*)\}/g;

/** What a selector sets, over every rule that names it. */
interface Rule {
	valueOf(property: string): string;
}

export class Stylesheet {
	constructor(private readonly css: string) {}

	static read(path: string): Stylesheet {
		return new Stylesheet(cssOf(path, { source: readFileSync(path, "utf8") }));
	}

	rule(selector: string): Rule {
		const declarations = Array.from(this.css.matchAll(RULE))
			.filter((rule) => listed(itemAt(rule, 1)).includes(selector))
			.flatMap((rule) => itemAt(rule, 2).split(";"))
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
