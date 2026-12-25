import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path/posix";

const SVELTE_SCRIPT = /<script\b(?:"[^"]*"|[^">])*>(.*?)<\/script>/gs;

/** The text of each file under `root` by its path from there, tests and the
 *  type checks beside a component left out. */
export function sourcesUnder(root: string): Map<string, string> {
	return new Map(
		readdirSync(root, { recursive: true, encoding: "utf8" })
			.filter((path) => /\.(ts|svelte)$/.test(path))
			.filter((path) => !/\.(test|types)\.ts$|(^|\/)__tests__\//.test(path))
			.map((path) => [path, readFileSync(join(root, path), "utf8")]),
	);
}

/** The scripts of the component at `path`, or the whole of any other file. */
export function codeOf(
	path: string,
	{ source }: { readonly source: string },
): string {
	if (!path.endsWith(".svelte")) return source;

	return Array.from(source.matchAll(SVELTE_SCRIPT))
		.map(([, script]) => script)
		.join("\n");
}
