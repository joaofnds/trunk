import { matchesGlob } from "node:path";
import { itemAt } from "../src/lib/item-at.js";

const FRONTMATTER = /^---\n(.*?)\n---\n/s;
const LISTED_PATH = /^ {2}- "(.+)"$/gm;

/** The paths a rule is loaded for that hold no file, so a move that leaves one
 *  behind stops the rule from loading for the file that moved. */
export function pathsWithoutFiles(
	rule: string,
	files: readonly string[],
): string[] {
	const frontmatter = rule.match(FRONTMATTER)?.[1] ?? "";
	const listed = Array.from(frontmatter.matchAll(LISTED_PATH), (entry) =>
		itemAt(entry, 1),
	);

	return listed.filter(
		(path) =>
			!files.some(
				(file) => matchesGlob(file, path) || file.startsWith(`${path}/`),
			),
	);
}
