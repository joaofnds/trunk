import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";

/** Every file git tracks or would add, by its path from the repository's root. */
export function repositoryFiles(): string[] {
	const listed = execFileSync(
		"git",
		["ls-files", "--cached", "--others", "--exclude-standard"],
		{ encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
	);

	return listed.split("\n").filter((path) => path !== "" && existsSync(path));
}
