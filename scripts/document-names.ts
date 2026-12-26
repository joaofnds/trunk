import { readFileSync } from "node:fs";
import { itemAt } from "../src/lib/item-at.js";
import { repositoryFiles } from "./repository-files.js";

const CODE =
	/\.(?:rs|ts|svelte|css|toml|yml|sh|py|grit)$|(?:^|\/)justfile$|^biome\.json$/;

const FENCED = /```[\s\S]*?```/g;
const QUOTED_NAME = /`([A-Za-z_][\w:.]*)(?:\([^`\n]*\))?`/g;
const WORD = /[A-Za-z_]\w*/g;

/** An underscore or a capital inside tells a name of the code from an English word. */
const NAME = /[A-Za-z]_[A-Za-z]|[a-z][A-Z]/;

export function wordsInCode(): Set<string> {
	const words = new Set<string>();
	for (const file of repositoryFiles()) {
		for (const part of file.split("/")) {
			words.add(part.replace(/\..*$/, ""));
		}
		if (!CODE.test(file)) continue;

		for (const [word] of readFileSync(file, "utf8").matchAll(WORD)) {
			words.add(word);
		}
	}

	return words;
}

export function namesIn(text: string): string[] {
	const names = Array.from(text.replace(FENCED, "").matchAll(QUOTED_NAME))
		.flatMap((quoted) => itemAt(quoted, 1).match(WORD) ?? [])
		.filter((word) => NAME.test(word));

	return Array.from(new Set(names));
}
