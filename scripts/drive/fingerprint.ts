import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";

/** The sha256 of every file under the given directories, by path. */
export function fingerprint(...dirs: readonly string[]): Map<string, string> {
	const hashes = new Map<string, string>();
	for (const dir of dirs) {
		for (const entry of readdirSync(dir, {
			recursive: true,
			withFileTypes: true,
		})) {
			if (!entry.isFile()) continue;
			const path = join(entry.parentPath, entry.name);
			const hash = createHash("sha256").update(readFileSync(path));
			hashes.set(`${dir}:${relative(dir, path)}`, hash.digest("hex"));
		}
	}
	return hashes;
}

/** The paths whose hash differs between two fingerprints, or that only one has. */
export function changedBetween(
	before: Map<string, string>,
	after: Map<string, string>,
): string[] {
	return Array.from(new Set([...before.keys(), ...after.keys()])).filter(
		(path) => before.get(path) !== after.get(path),
	);
}
