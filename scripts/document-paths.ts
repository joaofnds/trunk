import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";

/** What records a past state, so the paths it names are the ones of its day. */
const RECORDS =
	/^docs\/(history|decisions|research)\/|-changelog\.md$|^docs\/commit-graph-mutation-ledger\.md$/;

const QUOTED_PATH =
	/`((?:src|src-tauri|scripts|tests|docs|\.github|\.claude)\/[\w./-]+\.(?:rs|ts|svelte|css|md|py|sh|json|toml|yml))(?::[\d-]+)?`/g;

const FILES = execFileSync(
	"git",
	["ls-files", "--cached", "--others", "--exclude-standard"],
	{ encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
)
	.split("\n")
	.filter((path) => path !== "" && existsSync(path));

export function currentDocuments(): string[] {
	return FILES.filter((path) => path.endsWith(".md") && !RECORDS.test(path));
}

/** The files `document` names that are not there, by a path from the repository's root
 *  or from a crate's. */
export function missingFilesNamedIn(document: string): string[] {
	return [...readFileSync(document, "utf8").matchAll(QUOTED_PATH)]
		.map(([, path]) => path)
		.filter(
			(path) =>
				!FILES.some((file) => file === path || file.endsWith(`/${path}`)),
		);
}
