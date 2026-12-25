import { readFileSync } from "node:fs";
import { repositoryFiles } from "./repository-files.js";

const RECORDS =
	/^docs\/(history|decisions|research)\/|-changelog\.md$|^docs\/commit-graph-mutation-ledger\.md$/;

const QUOTED_PATH =
	/`((?:src|src-tauri|scripts|tests|docs|\.github|\.claude)\/[\w./-]+\.(?:rs|ts|svelte|css|md|py|sh|json|toml|yml))(?::[\d-]+)?`/g;

const FILES = repositoryFiles();

export function currentDocuments(): string[] {
	return FILES.filter((path) => path.endsWith(".md") && !RECORDS.test(path));
}

export function missingFilesNamedIn(document: string): string[] {
	return Array.from(readFileSync(document, "utf8").matchAll(QUOTED_PATH))
		.map(([, path]) => path)
		.filter(
			(path) =>
				!FILES.some((file) => file === path || file.endsWith(`/${path}`)),
		);
}
