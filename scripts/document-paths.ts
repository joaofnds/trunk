import { readFileSync } from "node:fs";
import { itemAt } from "../src/lib/item-at.js";
import { repositoryFiles } from "./repository-files.js";

const RECORDS =
	/^docs\/(decisions|research)\/|-changelog\.md$|^docs\/commit-graph-mutation-ledger\.md$/;

const QUOTED_PATH =
	/`((?:src|src-tauri|scripts|tests|docs|\.github|\.claude|\.boris)\/[\w./-]+\.(?:rs|ts|svelte|css|md|py|sh|json|toml|yml))(?::[\d-]+)?`/g;

const FILES = repositoryFiles();

export function currentDocuments(): string[] {
	return FILES.filter((path) => path.endsWith(".md") && !RECORDS.test(path));
}

export function missingFilesNamedIn(document: string): string[] {
	const named = Array.from(
		readFileSync(document, "utf8").matchAll(QUOTED_PATH),
		(quoted) => itemAt(quoted, 1),
	);

	return named.filter(
		(path) => !FILES.some((file) => file === path || file.endsWith(`/${path}`)),
	);
}
