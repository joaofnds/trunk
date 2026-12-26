const PROPERTY = /(--[\w-]+)\s*:\s*([^;{}]+)/g;
const LENGTH = /(?<![\w-])[\d.]+(?:px|rem|pt)\b/;

/** The custom properties a stylesheet hands a literal length. A rule that reads
 *  one shows only its `var()`, so no other guard sees the literal. */
export function rawProperties(css: string): string[] {
	return Array.from(css.matchAll(PROPERTY))
		.filter(([, , value]) => LENGTH.test(value))
		.map(([, name, value]) => `${name}: ${value.replace(/\s+/g, " ").trim()}`);
}
