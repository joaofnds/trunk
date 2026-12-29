import { utimesSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export function ageFile(
	dir: string | undefined,
	name: string,
	ageMs: number,
	now: number,
): string {
	const path = join(dir as string, name);
	writeFileSync(path, "stacks");
	const seconds = (now - ageMs) / 1000;
	utimesSync(path, seconds, seconds);

	return path;
}
