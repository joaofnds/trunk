import { added, changedFile, hunkWith, removed } from "../changed-file.js";
import type { CreditedReader } from "../credited-reader.js";

export const old = removed("retry(1000)", 7);

export const line = added("retry(2500)", 12);

export const next = added("retry(5000)", 13);

export function changedAt(path: string) {
	return changedFile([hunkWith("@@ -7 +12,2 @@", [old, line, next])], path);
}

export function filesRead(reader: CreditedReader) {
	return reader.authors.asked.map(({ path, side }) => ({ path, side }));
}
