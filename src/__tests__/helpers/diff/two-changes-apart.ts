import type { DiffHunk } from "../../../lib/command-replies.js";
import {
	added,
	changedFile,
	hunkWith,
	removed,
	unchanged,
} from "../changed-file.js";
import { testDiff } from "./diff-panel-files.js";
import { openFolded } from "./folded-diff.js";

const FIRST = testDiff.hunks[0];
const GAP = Array.from({ length: 21 }, (_, i) =>
	unchanged(`gap ${i + 1}`, i + 4, i + 5),
);
const RENAME: DiffHunk = {
	...hunkWith("@@ -25 +26,2 @@", [
		{ ...removed("user.name", 25), pairing: { kind: "partner", line: 2 } },
		{ ...added("user.id", 26), pairing: { kind: "alone" } },
		{ ...added("user.fullName", 27), pairing: { kind: "partner", line: 0 } },
	]),
	fingerprint: "second",
};

/** Two changes side by side with 21 unchanged lines folded away between them. */
export function openTwoChangesApart(): void {
	const whole = hunkWith("@@ -1,25 +1,27 @@", [
		...FIRST.lines,
		...GAP,
		...RENAME.lines,
	]);
	openFolded(
		async () => changedFile([whole]),
		"split",
		changedFile([FIRST, RENAME]),
	);
}
