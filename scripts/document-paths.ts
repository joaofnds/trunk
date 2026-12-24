import { readFileSync } from "node:fs";
import { repositoryFiles } from "./repository-files.js";

/** What records a past state, so the paths it names are the ones of its day. */
const RECORDS =
	/^docs\/(history|decisions|research)\/|-changelog\.md$|^docs\/commit-graph-mutation-ledger\.md$/;

const QUOTED_PATH =
	/`((?:src|src-tauri|scripts|tests|docs|\.github|\.claude)\/[\w./-]+\.(?:rs|ts|svelte|css|md|py|sh|json|toml|yml))(?::[\d-]+)?`/g;

const FILES = repositoryFiles();

export function currentDocuments(): string[] {
	return FILES.filter((path) => path.endsWith(".md") && !RECORDS.test(path));
}

/** The files `document` names that are not there, by a path from the repository's root
 *  or from a crate's. */
export function missingFilesNamedIn(document: string): string[] {
	return Array.from(readFileSync(document, "utf8").matchAll(QUOTED_PATH))
		.map(([, path]) => path)
		.filter(
			(path) =>
				!FILES.some((file) => file === path || file.endsWith(`/${path}`)),
		);
}
