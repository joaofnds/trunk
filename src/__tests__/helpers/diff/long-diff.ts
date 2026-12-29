import type { DiffHunk, FileDiff } from "../../../lib/command-replies.js";
import { changedFile, hunkWith, unchanged } from "../changed-file.js";

export function numberedHunk(from: number, to: number, tail = ""): DiffHunk {
	const count = to - from + 1;
	const lines = Array.from({ length: count }, (_, i) =>
		unchanged(`line ${from + i}${tail}`, from + i),
	);

	return hunkWith(`@@ -${from},${count} +${from},${count} @@`, lines);
}

export function fortyHunks(first: number, tail = ""): FileDiff {
	const hunks = Array.from({ length: 40 }, (_, index) => {
		const from = index * 100 + first;
		return numberedHunk(from, from + 4, tail);
	});
	return changedFile(hunks, "big.txt");
}
