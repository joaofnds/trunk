import { itemAt } from "../../lib/item-at.js";
import { stylesOf } from "./markup-guards/source-files.js";

const DECLARATION = /^\t(--[\w-]+):\s([^;]+);/gm;
const UNITS = /^calc\((\d+) \* var\(--u\)\)$/;

/** The custom properties a stylesheet declares at the top of its one block, each
 *  value on one line however the formatter broke it. */
export class DeclaredTokens {
	private readonly values: ReadonlyMap<string, string>;

	constructor(stylesheet: "tokens.css" | "theme.css") {
		this.values = new Map(
			Array.from(
				stylesOf(stylesheet).matchAll(DECLARATION),
				(declaration): [string, string] => [
					itemAt(declaration, 1),
					onOneLine(itemAt(declaration, 2)),
				],
			),
		);
	}

	entries(prefix = "--"): [string, string][] {
		return Array.from(this.values).filter(([name]) => name.startsWith(prefix));
	}

	names(prefix = "--"): string[] {
		return this.entries(prefix).map(([name]) => name);
	}

	valueOf(name: string): string | undefined {
		return this.values.get(name);
	}

	/** How many units long a token on the scale is. */
	unitsOf(name: string): number {
		return Number(this.valueOf(name)?.match(UNITS)?.[1]);
	}
}

function onOneLine(value: string): string {
	return value
		.replace(/\s+/g, " ")
		.replace(/\(\s+/g, "(")
		.replace(/\s+\)/g, ")")
		.trim();
}
