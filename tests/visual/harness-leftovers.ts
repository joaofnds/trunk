import { spawnSync } from "node:child_process";
import { readdirSync } from "node:fs";

export function fixtureRepositoriesIn(directory: string): string[] {
	return readdirSync(directory).filter((entry) =>
		entry.startsWith("trunk-visual-"),
	);
}

export function processesNaming(directory: string): string[] {
	// Without LC_ALL, pgrep fails where any program's arguments are not UTF-8.
	const found = spawnSync("pgrep", ["-f", directory], {
		encoding: "utf8",
		env: { ...process.env, LC_ALL: "C" },
	});
	if (found.status === 1) return [];

	if (found.status !== 0) throw new Error(`pgrep failed: ${found.stderr}`);

	return found.stdout.split("\n").filter(Boolean);
}
