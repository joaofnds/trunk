import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const HARNESS_ROOTS = [
	"tests/app/harness",
	"tests/app/drivers",
	"tests/app/fakes",
];

export function sourcesMatching(
	pattern: RegExp,
	roots: string[] = HARNESS_ROOTS,
): string[] {
	return roots
		.flatMap(sourcesUnder)
		.filter((path) => pattern.test(readFileSync(path, "utf8")));
}

function sourcesUnder(root: string): string[] {
	return readdirSync(root, { recursive: true, withFileTypes: true })
		.filter((entry) => entry.isFile() && entry.name.endsWith(".ts"))
		.map((entry) => join(entry.parentPath, entry.name));
}
