import type { DiffHunk, FileDiff } from "../../lib/command-replies.js";
import { changedFile, hunkWith, unchanged } from "./diff-row-fixture.js";

/** A hunk of the unchanged lines `from` to `to`, each reading its number. */
export function numberedHunk(from: number, to: number, tail = ""): DiffHunk {
	const count = to - from + 1;
	const lines = Array.from({ length: count }, (_, i) =>
		unchanged(`line ${from + i}${tail}`, from + i),
	);
	return hunkWith(`@@ -${from},${count} +${from},${count} @@`, lines);
}

/** Forty hunks of five lines, a hundred lines apart, the first at `first`. */
export function fortyHunks(first: number, tail = ""): FileDiff {
	const hunks = Array.from({ length: 40 }, (_, i) => {
		const from = i * 100 + first;
		return numberedHunk(from, from + 4, tail);
	});
	return changedFile(hunks, "big.txt");
}
